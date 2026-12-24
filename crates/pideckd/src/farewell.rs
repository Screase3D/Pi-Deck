//! Lets go of shared folders before the deck switches off. Once that has
//! begun, the Wi-Fi may be gone first, and then every folder would hold it up
//! until its time runs out.

use futures_lite::StreamExt;
use zbus::zvariant::OwnedFd;
use zbus::{Connection, Proxy};

use crate::shares::Shares;

/// Holds the end back until it is dropped, for five seconds at most.
async fn hold(logind: &Proxy<'_>) -> zbus::Result<OwnedFd> {
    let why = ("shutdown", "Pi-Deck", "Lets go of shared folders", "delay");
    logind.call("Inhibit", &why).await
}

async fn wait(connection: &Connection, shares: &Shares) -> zbus::Result<()> {
    let logind = Proxy::new(
        connection,
        "org.freedesktop.login1",
        "/org/freedesktop/login1",
        "org.freedesktop.login1.Manager",
    )
    .await?;
    let mut news = logind.receive_signal("PrepareForShutdown").await?;
    let mut lock = Some(hold(&logind).await?);
    while let Some(signal) = news.next().await {
        if signal.body().deserialize::<bool>()? {
            shares.leave().await;
            lock = None;
        } else if lock.is_none() {
            // Something has called it off.
            lock = Some(hold(&logind).await?);
            shares.restore(connection).await;
        }
    }
    Ok(())
}

pub async fn watch(connection: Connection, shares: Shares) {
    if let Err(e) = wait(&connection, &shares).await {
        tracing::warn!("shared folders may hold up switching off: {e}");
    }
}
