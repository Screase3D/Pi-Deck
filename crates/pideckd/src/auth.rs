//! Asks polkit whether a caller may do something.

use std::collections::HashMap;

use zbus::Connection;
use zbus::message::Header;
use zbus::zvariant::Value;

use crate::service::ApiError;

#[derive(Clone, Copy, Debug)]
pub enum Action {
    /// Profiles, fan and other settings that can be taken back.
    Tune,
    /// Starting the deck with a clock or voltage beyond the regular one.
    Boot,
    /// Installing and removing programs of the catalogue.
    Apps,
    /// Settings of the computer itself.
    System,
    /// Installing another version of Pi-Deck.
    Update,
}

impl Action {
    fn id(self) -> &'static str {
        match self {
            Self::Tune => "io.github.screase3d.pideck.tune",
            Self::Boot => "io.github.screase3d.pideck.boot",
            Self::Apps => "io.github.screase3d.pideck.apps",
            Self::System => "io.github.screase3d.pideck.system",
            Self::Update => "io.github.screase3d.pideck.update",
        }
    }
}

/// In the simulation everything is allowed. That is safe, because it runs as a
/// normal user on the session bus and never touches the hardware.
#[derive(Clone, Copy)]
pub struct Guard {
    simulated: bool,
}

impl Guard {
    pub fn new(simulated: bool) -> Self {
        Self { simulated }
    }

    /// The user behind a call.
    pub async fn user(
        connection: &Connection,
        header: &Header<'_>,
    ) -> Result<Option<u32>, ApiError> {
        let sender = header
            .sender()
            .ok_or_else(|| ApiError::NotAuthorized("unknown caller".into()))?;
        Ok(zbus::fdo::DBusProxy::new(connection)
            .await?
            .get_connection_unix_user(sender.to_owned().into())
            .await
            .ok())
    }

    /// Returns the user behind the call if polkit agrees.
    pub async fn check(
        &self,
        connection: &Connection,
        header: &Header<'_>,
        action: Action,
    ) -> Result<Option<u32>, ApiError> {
        let sender = header
            .sender()
            .ok_or_else(|| ApiError::NotAuthorized("unknown caller".into()))?;
        let uid = Self::user(connection, header).await?;
        if self.simulated {
            return Ok(uid);
        }

        /// Lets polkit show a dialog for the password.
        const ALLOW_INTERACTION: u32 = 1;
        let subject = (
            "system-bus-name",
            HashMap::from([("name", Value::from(sender.as_str()))]),
        );
        let details: HashMap<&str, &str> = HashMap::new();
        let reply = connection
            .call_method(
                Some("org.freedesktop.PolicyKit1"),
                "/org/freedesktop/PolicyKit1/Authority",
                Some("org.freedesktop.PolicyKit1.Authority"),
                "CheckAuthorization",
                &(subject, action.id(), details, ALLOW_INTERACTION, ""),
            )
            .await
            .map_err(|e| ApiError::NotAuthorized(format!("polkit does not answer: {e}")))?;
        let body = reply.body();
        let (allowed, _challenge, _details): (bool, bool, HashMap<String, String>) =
            body.deserialize()?;
        if allowed {
            Ok(uid)
        } else {
            Err(ApiError::NotAuthorized(format!(
                "not allowed: {}",
                action.id()
            )))
        }
    }
}
