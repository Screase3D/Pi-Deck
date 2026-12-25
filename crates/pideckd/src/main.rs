//! Pi-Deck system daemon. The only part of Pi-Deck that runs as root.

mod auth;
mod farewell;
mod hands;
mod log;
mod notify;
mod packages;
mod power;
mod selftest;
mod service;
mod shares;
mod updater;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use pideck_core::alert::Alert;
use pideck_core::engine::Engine;
use pideck_core::sim::SimHandle;
use pideck_core::stress::Tally;
use pideck_core::trial::Restart;
use pideck_core::{BUS_NAME, OBJECT_PATH, pi, sim};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::MissedTickBehavior;

use crate::auth::Guard;
use crate::hands::Hands;
use crate::packages::Packages;
use crate::selftest::SelfTest;
use crate::service::{
    AppsApi, AssistantApi, BootApi, JournalApi, SelfTestApi, SensorsApi, SettingsApi, SharesApi,
    UpdatesApi,
};
use crate::shares::Shares;
use crate::updater::Updater;

#[derive(Parser)]
#[command(name = "pideckd", version, about = "System daemon of Pi-Deck")]
struct Args {
    /// Run on the session bus with a simulated Raspberry Pi 5.
    #[arg(long)]
    simulate: bool,

    /// Hand the fan back to the kernel and exit.
    #[arg(long, conflicts_with = "simulate")]
    release_fan: bool,

    /// Load all cores for a while and check their arithmetic, without D-Bus.
    #[arg(long, value_name = "SECONDS", conflicts_with = "simulate")]
    stress: Option<u64>,

    /// Where settings and journal live.
    #[arg(long, value_name = "DIR")]
    state_dir: Option<PathBuf>,

    /// Where downloaded packages live.
    #[arg(long, value_name = "DIR")]
    cache_dir: Option<PathBuf>,
}

/// Engine shared between the clock and the D-Bus calls.
#[derive(Clone)]
pub struct Shared(Arc<Mutex<Engine>>);

impl Shared {
    /// Runs `work` with the engine on a thread that may block, because
    /// readings start helper programs and changes wait for the disk.
    pub async fn with<T, F>(&self, work: F) -> T
    where
        T: Send + 'static,
        F: FnOnce(&mut Engine) -> T + Send + 'static,
    {
        let engine = self.0.clone();
        let task = tokio::task::spawn_blocking(move || {
            // A panic in one request must not take the fan control down.
            work(&mut engine.lock().unwrap_or_else(PoisonError::into_inner))
        });
        match task.await {
            Ok(value) => value,
            Err(e) => std::panic::resume_unwind(e.into_panic()),
        }
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    let to_journal = std::env::var_os("JOURNAL_STREAM").is_some();
    let log = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("PIDECK_LOG")
                // zbus complains about its own farewell at every stop.
                .unwrap_or_else(|_| "info,zbus=error".into()),
        )
        .with_writer(log::Priorities(to_journal))
        .with_ansi(!to_journal)
        .with_target(false);
    if to_journal {
        log.without_time().init();
    } else {
        log.init();
    }

    if args.release_fan {
        return pi::release_fan().context("cannot release the fan");
    }
    if let Some(seconds) = args.stress {
        return stress(Duration::from_secs(seconds));
    }
    let sim = args.simulate.then(|| sim::board().1);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    // Only a simulated deck comes back from a restart.
    while let Some(restart) = runtime.block_on(run(&args, sim.as_ref()))? {
        let Some(sim) = &sim else { break };
        tracing::info!("the simulated deck restarts, trial: {}", restart.trial);
        std::thread::sleep(Duration::from_millis(1500));
        sim.restart(restart.trial);
    }
    Ok(())
}

/// The part of the stress test that runs in a process of its own. Prints the
/// checked rounds and the errors among them.
fn stress(duration: Duration) -> Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicBool, Ordering};

    // Must not outlive the daemon, nor get in the way of the fan control.
    rustix::process::set_parent_process_death_signal(Some(rustix::process::Signal::KILL))?;
    rustix::process::nice(5)?;
    let tally = Tally::default();
    let stop = AtomicBool::new(false);
    let report = || {
        let rounds = tally.rounds.load(Ordering::Relaxed);
        let errors = tally.errors.load(Ordering::Relaxed);
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{rounds} {errors}").and_then(|()| out.flush());
        errors
    };
    std::thread::scope(|scope| {
        let work = scope.spawn(|| pideck_core::stress::run(duration, &tally, &stop));
        while !work.is_finished() {
            std::thread::sleep(Duration::from_millis(500));
            if report() > 0 {
                stop.store(true, Ordering::Relaxed);
            }
        }
    });
    anyhow::ensure!(report() == 0, "wrong results");
    Ok(())
}

async fn announce(connection: &zbus::Connection, alert: &Alert) {
    let send = async {
        let emitter = zbus::object_server::SignalEmitter::new(connection, OBJECT_PATH)?;
        let text = serde_json::to_string(alert).unwrap_or_default();
        SensorsApi::alert(&emitter, &text).await
    };
    if let Err(e) = send.await {
        tracing::warn!("cannot announce an alert: {e}");
    }
}

/// Runs until the daemon is told to stop, or until the deck restarts.
async fn run(args: &Args, sim: Option<&SimHandle>) -> Result<Option<Restart>> {
    let (default_state, default_cache) = if args.simulate {
        let base = std::env::temp_dir().join("pideck-simulation");
        (base.join("state"), base.join("cache"))
    } else {
        ("/var/lib/pideck".into(), "/var/cache/pideck".into())
    };
    let state_dir = args.state_dir.clone().unwrap_or(default_state);
    let cache_dir = args.cache_dir.clone().unwrap_or(default_cache);
    for directory in [&state_dir, &cache_dir] {
        std::fs::create_dir_all(directory)
            .with_context(|| format!("cannot create {}", directory.display()))?;
    }

    let board = sim.map_or_else(pi::board, SimHandle::board);
    let engine = Engine::open(board, &state_dir).context("cannot open the state")?;
    let machine = engine.machine();
    tracing::info!(
        "Pi-Deck {} on {:?}, fan: {}, clock: {}, power sensor: {}",
        pideck_core::VERSION,
        machine.model,
        machine.has_fan,
        machine.has_clock_control,
        machine.has_power_sensor,
    );
    let engine = Shared(Arc::new(Mutex::new(engine)));
    let updater = Updater::new(engine.clone(), cache_dir.clone(), args.simulate);
    let packages = Packages::new(engine.clone(), cache_dir.clone(), args.simulate);
    let shares = Shares::new(
        engine.clone(),
        args.simulate.then(|| state_dir.join("shares")),
    );
    let hands = Hands::new(
        engine.clone(),
        updater.clone(),
        packages.clone(),
        shares.clone(),
    );
    let selftest = SelfTest::new(
        engine.clone(),
        hands.clone(),
        shares.clone(),
        updater.clone(),
        cache_dir,
        args.simulate,
    );
    let guard = Guard::new(args.simulate);

    let builder = if args.simulate {
        zbus::connection::Builder::session()?
    } else {
        zbus::connection::Builder::system()?
    };
    let connection = builder
        .serve_at(OBJECT_PATH, SensorsApi::new(engine.clone()))?
        .serve_at(OBJECT_PATH, SettingsApi::new(engine.clone(), guard))?
        .serve_at(
            OBJECT_PATH,
            JournalApi::new(engine.clone(), hands.clone(), guard),
        )?
        .serve_at(
            OBJECT_PATH,
            BootApi::new(engine.clone(), packages.clone(), guard),
        )?
        .serve_at(OBJECT_PATH, AppsApi::new(packages.clone(), guard))?
        .serve_at(OBJECT_PATH, SharesApi::new(shares.clone(), guard))?
        .serve_at(OBJECT_PATH, AssistantApi::new(engine.clone(), hands, guard))?
        .serve_at(OBJECT_PATH, SelfTestApi::new(selftest, guard))?
        .serve_at(OBJECT_PATH, UpdatesApi::new(updater.clone(), guard))?
        .name(BUS_NAME)?
        .build()
        .await
        .context("cannot take the D-Bus name")?;
    updater.announce_on(connection.clone());
    packages.announce_on(connection.clone());

    notify::ready();
    {
        let (shares, connection) = (shares.clone(), connection.clone());
        tokio::spawn(async move { shares.restore(&connection).await });
    }
    if !args.simulate {
        tokio::spawn(farewell::watch(connection.clone(), shares.clone()));
        tokio::spawn(packages.clone().finish_cut_off());
    }
    let checks = tokio::spawn(updater.clone().check_daily());

    let mut clock = tokio::time::interval(Duration::from_secs(1));
    clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    if !args.simulate && engine.with(|e| e.boot_status().trial.is_some()).await {
        power::watch_for_hangs(&connection).await;
    }
    // A restart waits until no package is left in the middle.
    let mut due = None;
    let end = loop {
        tokio::select! {
            _ = clock.tick() => {
                let (restart, alerts) = engine.with(|e| (e.tick(), e.take_alerts())).await;
                // Only sent after a finished step, so a stuck one gets us restarted.
                notify::alive();
                for alert in alerts {
                    announce(&connection, &alert).await;
                }
                due = restart.or(due);
                if let Some(restart) = due.take_if(|_| !packages.busy()) {
                    if args.simulate {
                        break Some(restart);
                    }
                    if let Err(e) = power::restart(&connection, restart).await {
                        tracing::error!("cannot restart the deck: {e}");
                        let _ = engine.with(Engine::cancel_trial).await;
                    }
                }
            }
            _ = terminate.recv() => break None,
            _ = interrupt.recv() => break None,
        }
    };
    checks.abort();
    notify::stopping();
    engine.with(Engine::release).await;
    // Clones of it live on in tasks, waiting for them would take forever.
    if let Err(e) = connection.close().await {
        tracing::debug!("closing the bus: {e}");
    }
    tracing::info!("stopped, the kernel controls the fan again");
    Ok(end)
}
