//! Pi-Deck system daemon. The only part of Pi-Deck that runs as root.

mod auth;
mod notify;
mod service;
mod updater;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use pideck_core::engine::Engine;
use pideck_core::{BUS_NAME, OBJECT_PATH, pi, sim};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::MissedTickBehavior;

use crate::auth::Guard;
use crate::service::{JournalApi, SensorsApi, SettingsApi, UpdatesApi};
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
                .unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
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
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?
        .block_on(run(args))
}

async fn run(args: Args) -> Result<()> {
    let (default_state, default_cache) = if args.simulate {
        let base = std::env::temp_dir().join("pideck-simulation");
        (base.join("state"), base.join("cache"))
    } else {
        ("/var/lib/pideck".into(), "/var/cache/pideck".into())
    };
    let state_dir = args.state_dir.unwrap_or(default_state);
    let cache_dir = args.cache_dir.unwrap_or(default_cache);
    for directory in [&state_dir, &cache_dir] {
        std::fs::create_dir_all(directory)
            .with_context(|| format!("cannot create {}", directory.display()))?;
    }

    let board = if args.simulate {
        sim::board().0
    } else {
        pi::board()
    };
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
    let updater = Updater::new(engine.clone(), cache_dir, args.simulate);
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
            JournalApi::new(engine.clone(), updater.clone(), guard),
        )?
        .serve_at(OBJECT_PATH, UpdatesApi::new(updater.clone(), guard))?
        .name(BUS_NAME)?
        .build()
        .await
        .context("cannot take the D-Bus name")?;
    updater.announce_on(connection.clone());

    notify::ready();
    let checks = tokio::spawn(updater.clone().check_daily());

    let mut clock = tokio::time::interval(Duration::from_secs(1));
    clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    loop {
        tokio::select! {
            _ = clock.tick() => {
                engine.with(Engine::tick).await;
                // Only sent after a finished step, so a stuck one gets us restarted.
                notify::alive();
            }
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
        }
    }
    checks.abort();
    notify::stopping();
    engine.with(Engine::release).await;
    tracing::info!("stopped, the kernel controls the fan again");
    Ok(())
}
