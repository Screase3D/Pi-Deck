//! Calls to the daemon.

use anyhow::{Context, Result, anyhow};
use pideck_core::alert::Alert;
use pideck_core::assistant::{Level, Proposal, Request};
use pideck_core::boot::BootConfig;
use pideck_core::health::Severity;
use pideck_core::host::Session;
use pideck_core::journal::Entry;
use pideck_core::selftest::Answer;
use pideck_core::services::Unit;
use pideck_core::snapshot::Machine;
use pideck_core::trial::BootStatus;
use pideck_core::tuner::Limits;
use pideck_core::update::Candidate;
use pideck_core::{BUS_NAME, OBJECT_PATH, Setting, Snapshot};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use zbus::blocking::Connection;
use zbus::zvariant::DynamicType;

use crate::Settings;
use crate::text::say;

#[derive(Deserialize)]
pub struct UpdateStatus {
    pub installed: String,
    pub offered: Option<Candidate>,
    pub checked: Option<u64>,
    pub fault: Option<Fault>,
}

#[derive(Deserialize)]
pub struct Fault {
    pub message: String,
}

/// See `AssistantApi::status` of the daemon.
#[derive(Deserialize)]
pub struct AssistantStatus {
    pub level: Level,
    pub proposals: Vec<Proposal>,
}

/// See `hands::Report` of the daemon.
#[derive(Deserialize, Serialize)]
pub struct Report {
    pub startup_s: Option<f32>,
    pub findings: Vec<Finding>,
}

#[derive(Deserialize, Serialize)]
pub struct Finding {
    pub id: String,
    pub kind: String,
    pub severity: Severity,
    pub text: String,
    pub remedy: Option<Request>,
    pub hidden: bool,
}

/// See `pideck_core::host::HostState`.
#[derive(Deserialize)]
pub struct Host {
    pub hostname: String,
    pub timezone: String,
    pub language: String,
    pub keyboard: String,
    pub wifi_country: Option<String>,
    pub ssh: Option<bool>,
    pub session: Option<String>,
    pub sessions: Vec<Session>,
    pub autologin_user: Option<String>,
    pub login_screen: Option<String>,
}

/// See `packages::Preview` of the daemon.
#[derive(Deserialize)]
pub struct UpgradePlan {
    pub install: Vec<String>,
    pub upgrade: Vec<String>,
    pub download: u64,
}

/// See `packages::Repair` of the daemon.
#[derive(Deserialize)]
pub struct RepairPlan {
    pub unfinished: Vec<String>,
    pub install: Vec<String>,
    pub upgrade: Vec<String>,
    pub remove: Vec<String>,
}

/// See `packages::Listed` of the daemon.
#[derive(Deserialize)]
pub struct App {
    pub id: String,
    pub name: String,
    pub de: String,
    pub en: String,
    pub installed: bool,
}

/// See `packages::Status` of the daemon.
#[derive(Deserialize)]
pub struct AppStatus {
    pub phase: String,
    pub progress: Option<u8>,
    pub fault: Option<String>,
}

pub struct Client {
    connection: Connection,
}

impl Client {
    pub fn connect(simulate: bool) -> Result<Self> {
        let connection = if simulate {
            Connection::session()
        } else {
            Connection::system()
        }
        .context(say("kein Zugang zum D-Bus", "cannot reach D-Bus"))?;
        Ok(Self { connection })
    }

    fn call<A, R>(&self, interface: &str, method: &str, args: &A) -> Result<R>
    where
        A: serde::Serialize + DynamicType,
        R: DeserializeOwned + zbus::zvariant::Type,
    {
        let interface = format!("{BUS_NAME}.{interface}");
        let reply = self
            .connection
            .call_method(
                Some(BUS_NAME),
                OBJECT_PATH,
                Some(interface.as_str()),
                method,
                args,
            )
            .map_err(explain)?;
        Ok(reply.body().deserialize()?)
    }

    fn json<A, R>(&self, interface: &str, method: &str, args: &A) -> Result<R>
    where
        A: serde::Serialize + DynamicType,
        R: DeserializeOwned,
    {
        let text: String = self.call(interface, method, args)?;
        serde_json::from_str(&text).context(say(
            "Dienst und Kommandozeile passen nicht zusammen",
            "daemon and command line do not match",
        ))
    }

    pub fn snapshot_json(&self) -> Result<String> {
        self.call("Sensors", "Snapshot", &())
    }

    pub fn snapshot(&self) -> Result<Snapshot> {
        self.json("Sensors", "Snapshot", &())
    }

    pub fn alerts(&self) -> Result<Vec<Alert>> {
        self.json("Sensors", "Alerts", &())
    }

    pub fn settings(&self) -> Result<Settings> {
        self.json("Settings", "Get", &())
    }

    /// Returns the journal entry or 0 if nothing had to change.
    pub fn set(&self, setting: &Setting) -> Result<i64> {
        let text = serde_json::to_string(setting)?;
        self.call("Settings", "Set", &(text.as_str(), "cli"))
    }

    pub fn journal(&self, limit: u32) -> Result<Vec<Entry>> {
        self.json("Journal", "List", &(limit,))
    }

    pub fn undo(&self, id: i64) -> Result<i64> {
        self.call("Journal", "Undo", &(id, "cli"))
    }

    pub fn boot(&self) -> Result<BootStatus> {
        #[derive(Deserialize)]
        struct Answer {
            status: BootStatus,
        }
        Ok(self.json::<_, Answer>("Boot", "Status", &())?.status)
    }

    pub fn try_boot(&self, config: &BootConfig) -> Result<()> {
        self.call("Boot", "TryOut", &(serde_json::to_string(config)?,))
    }

    pub fn keep_boot(&self) -> Result<i64> {
        self.call("Boot", "Keep", &("cli",))
    }

    pub fn cancel_boot(&self) -> Result<()> {
        self.call("Boot", "Cancel", &())
    }

    pub fn search_clock(&self, limits: &Limits) -> Result<()> {
        self.call("Boot", "Search", &(serde_json::to_string(limits)?,))
    }

    pub fn stress(&self, seconds: u32) -> Result<()> {
        self.call("Boot", "Test", &(seconds,))
    }

    pub fn apps(&self) -> Result<Vec<App>> {
        self.json("Apps", "List", &())
    }

    pub fn host(&self) -> Result<Host> {
        self.json("Settings", "Host", &())
    }

    /// As the daemon tells it.
    pub fn host_details(&self) -> Result<serde_json::Value> {
        self.json("Settings", "Host", &())
    }

    pub fn preview_upgrade(&self) -> Result<UpgradePlan> {
        self.json("Apps", "PreviewUpgrade", &())
    }

    pub fn preview_repair(&self) -> Result<RepairPlan> {
        self.json("Apps", "PreviewRepair", &())
    }

    /// See `shares::Listed` of the daemon.
    pub fn shares(&self) -> Result<serde_json::Value> {
        self.json("Shares", "List", &())
    }

    pub fn add_share(&self, host: &str, name: &str, user: &str, password: &str) -> Result<String> {
        let wish = serde_json::json!({
            "host": host, "name": name, "user": user, "password": password,
        });
        self.call("Shares", "Add", &(wish.to_string(), "cli"))
    }

    pub fn remove_share(&self, id: &str) -> Result<i64> {
        self.call("Shares", "Remove", &(id, "cli"))
    }

    /// See `pideck_core::programs::Item`.
    pub fn programs(&self) -> Result<Vec<serde_json::Value>> {
        self.json("Apps", "Programs", &())
    }

    /// See `packages::Removal` of the daemon.
    pub fn preview_removal(&self, ids: &[String]) -> Result<serde_json::Value> {
        self.json("Apps", "PreviewRemoval", &(serde_json::to_string(ids)?,))
    }

    pub fn services(&self) -> Result<Vec<Unit>> {
        self.json("Settings", "Services", &())
    }

    /// See `pideck_core::tweak::Overview`.
    pub fn tweaks(&self) -> Result<serde_json::Value> {
        self.json("Settings", "Tweaks", &())
    }

    /// Bytes that could be freed, see `packages::Leftovers` of the daemon.
    pub fn leftovers(&self) -> Result<serde_json::Value> {
        self.json("Apps", "Leftovers", &())
    }

    pub fn upgrade(&self) -> Result<i64> {
        self.call("Apps", "Upgrade", &("cli",))
    }

    pub fn app_status(&self) -> Result<AppStatus> {
        self.json("Apps", "Status", &())
    }

    pub fn change_app(&self, id: &str, install: bool) -> Result<i64> {
        let method = if install { "Install" } else { "Remove" };
        self.call("Apps", method, &(id, "cli"))
    }

    pub fn machine(&self) -> Result<Machine> {
        self.json("Sensors", "Machine", &())
    }

    pub fn assistant(&self) -> Result<AssistantStatus> {
        self.json("Assistant", "Status", &())
    }

    pub fn check(&self) -> Result<Report> {
        self.json("Assistant", "Check", &())
    }

    /// Carries out one check of the self test, which takes a while.
    pub fn self_test(&self, name: &str) -> Result<Answer> {
        self.json("SelfTest", "Run", &(name,))
    }

    pub fn propose(&self, request: &Request, reason: &str) -> Result<Proposal> {
        let request = serde_json::to_string(request)?;
        self.json("Assistant", "Propose", &(request.as_str(), reason))
    }

    pub fn decide(&self, id: u32, accept: bool) -> Result<Proposal> {
        self.json("Assistant", "Decide", &(id, accept))
    }

    pub fn carry_out(&self, request: &Request) -> Result<i64> {
        let request = serde_json::to_string(request)?;
        self.call("Assistant", "CarryOut", &(request.as_str(), "cli"))
    }

    pub fn update_status(&self) -> Result<UpdateStatus> {
        self.json("Updates", "Status", &())
    }

    pub fn update_check(&self) -> Result<UpdateStatus> {
        self.json("Updates", "Check", &())
    }

    pub fn update_install(&self) -> Result<i64> {
        self.call("Updates", "Install", &("cli",))
    }
}

fn explain(error: zbus::Error) -> anyhow::Error {
    let zbus::Error::MethodError(name, message, _) = &error else {
        return error.into();
    };
    let message = message.as_deref().unwrap_or_default();
    if name.ends_with(".ServiceUnknown") || name.ends_with(".NameHasNoOwner") {
        return anyhow!(
            "{} systemctl status pideckd",
            say(
                "der Dienst läuft nicht, siehe",
                "the daemon is not running, see"
            )
        );
    }
    if name.ends_with(".NotAuthorized") && message.starts_with("not allowed:") {
        return anyhow::Error::new(NotAllowed);
    }
    anyhow!("{message}")
}

/// The service wants somebody else to ask, whatever the question.
#[derive(Debug)]
pub struct NotAllowed;

impl std::fmt::Display for NotAllowed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(say(
            "nicht erlaubt, über SSH bitte mit sudo versuchen",
            "not allowed, over SSH please try sudo",
        ))
    }
}

impl std::error::Error for NotAllowed {}
