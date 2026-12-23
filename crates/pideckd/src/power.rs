//! Restarts the deck through systemd.

use pideck_core::trial::Restart;
use zbus::Connection;
use zbus::zvariant::Value;

/// The firmware reads this once and then forgets it.
const TRY_BOOT: &str = "0 tryboot";
/// More than the hardware can count to, systemd feeds it more often.
const HANG_US: u64 = 20_000_000;

pub async fn restart(connection: &Connection, restart: Restart) -> zbus::Result<()> {
    const SERVICE: &str = "org.freedesktop.login1";
    const PATH: &str = "/org/freedesktop/login1";
    const INTERFACE: &str = "org.freedesktop.login1.Manager";
    tracing::info!("restarting the deck, trial: {}", restart.trial);
    if restart.trial {
        connection
            .call_method(
                Some(SERVICE),
                PATH,
                Some(INTERFACE),
                "SetRebootParameter",
                &TRY_BOOT,
            )
            .await?;
    }
    // Without asking anybody: the user has agreed before the trial began.
    connection
        .call_method(Some(SERVICE), PATH, Some(INTERFACE), "Reboot", &false)
        .await?;
    Ok(())
}

/// Lets the hardware restart the deck if it hangs, as long as nothing else has
/// been set up. Only for this start.
pub async fn watch_for_hangs(connection: &Connection) {
    const SERVICE: &str = "org.freedesktop.systemd1";
    const PATH: &str = "/org/freedesktop/systemd1";
    const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
    const PROPERTY: (&str, &str) = ("org.freedesktop.systemd1.Manager", "RuntimeWatchdogUSec");

    let set_up = async {
        let reply = connection
            .call_method(Some(SERVICE), PATH, Some(PROPERTIES), "Get", &PROPERTY)
            .await?;
        let current: Value<'_> = reply
            .body()
            .deserialize::<Value<'_>>()?
            .try_to_owned()?
            .into();
        let current = u64::try_from(current).unwrap_or(0);
        if current != 0 && current != u64::MAX {
            return Ok(());
        }
        let value = (PROPERTY.0, PROPERTY.1, Value::from(HANG_US));
        connection
            .call_method(Some(SERVICE), PATH, Some(PROPERTIES), "Set", &value)
            .await?;
        zbus::Result::Ok(())
    };
    if let Err(e) = set_up.await {
        tracing::warn!("a hanging deck has to be switched off by hand: {e}");
    }
}
