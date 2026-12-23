//! Asks for passwords when polkit needs one. On a desktop its own agent does
//! that, in the session of Pi-Deck the question appears in the interface.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result};
use zbus::blocking::Connection;
use zbus::interface;
use zbus::zvariant::{OwnedValue, Value};

use crate::link::{News, tell};

const PATH: &str = "/io/github/screase3d/PiDeck/PolkitAgent";
/// Checks the password with PAM and reports to polkit. Has the rights for it,
/// this program has not.
const HELPER: &str = "/usr/lib/polkit-1/polkit-agent-helper-1";
const ATTEMPTS: u32 = 3;

/// `None` stands for a user who does not want to.
type Answer = Option<String>;

#[derive(Default)]
struct Questions {
    last: u32,
    open: HashMap<u32, (String, Sender<Answer>)>,
}

/// Where answers from the interface arrive.
#[derive(Clone, Default)]
pub struct Desk(Arc<Mutex<Questions>>);

impl Desk {
    fn open(&self, cookie: &str) -> (u32, Receiver<Answer>) {
        let (sender, receiver) = channel();
        let mut questions = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        questions.last += 1;
        let id = questions.last;
        questions.open.insert(id, (cookie.to_owned(), sender));
        (id, receiver)
    }

    pub fn answer(&self, id: u32, answer: Answer) {
        let questions = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, sender)) = questions.open.get(&id) {
            let _ = sender.send(answer);
        }
    }

    fn cancel(&self, cookie: &str) {
        let questions = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        for (_, sender) in questions.open.values().filter(|(c, _)| c == cookie) {
            let _ = sender.send(None);
        }
    }

    fn close(&self, id: u32, ok: bool) {
        let mut questions = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        questions.open.remove(&id);
        tell(&News::Asked { id, ok });
    }
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.freedesktop.PolicyKit1.Error")]
enum Refusal {
    #[zbus(error)]
    ZBus(zbus::Error),
    Failed(String),
    Cancelled(String),
}

struct Agent {
    desk: Desk,
}

type Identity = (String, HashMap<String, OwnedValue>);

#[interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    async fn begin_authentication(
        &self,
        _action_id: String,
        message: String,
        _icon_name: String,
        _details: HashMap<String, String>,
        cookie: String,
        identities: Vec<Identity>,
    ) -> Result<(), Refusal> {
        let uids: Vec<u32> = identities
            .iter()
            .filter(|(kind, _)| kind == "unix-user")
            .filter_map(|(_, details)| u32::try_from(details.get("uid")?).ok())
            .collect();
        let own = rustix::process::getuid().as_raw();
        let user = uids
            .iter()
            .find(|uid| **uid == own)
            .or(uids.first())
            .and_then(|uid| user_name(*uid))
            .ok_or_else(|| Refusal::Failed("nobody may allow this".into()))?;
        let desk = self.desk.clone();
        let (done, result) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            let _ = done.send(authenticate(&desk, HELPER, &message, &user, &cookie));
        });
        match result.await {
            Ok(Ok(Verdict::Right)) => Ok(()),
            Ok(Ok(Verdict::Wrong)) => Err(Refusal::Failed("wrong password".into())),
            Ok(Ok(Verdict::GivenUp)) => Err(Refusal::Cancelled("dismissed".into())),
            Ok(Err(e)) => Err(Refusal::Failed(format!("{e:#}"))),
            Err(_) => Err(Refusal::Cancelled("no answer".into())),
        }
    }

    async fn cancel_authentication(&self, cookie: String) {
        self.desk.cancel(&cookie);
    }
}

fn user_name(uid: u32) -> Option<String> {
    let text = std::fs::read_to_string("/etc/passwd").ok()?;
    text.lines().find_map(|line| {
        let mut fields = line.split(':');
        let name = fields.next()?;
        (fields.nth(1)?.parse() == Ok(uid)).then(|| name.to_owned())
    })
}

/// Asks until the password is right, the user gives up or it was wrong too
/// often.
fn authenticate(
    desk: &Desk,
    helper: &str,
    message: &str,
    user: &str,
    cookie: &str,
) -> Result<Verdict> {
    let (id, answers) = desk.open(cookie);
    let mut result = Ok(Verdict::Wrong);
    for attempt in 0..ATTEMPTS {
        let ask = || {
            tell(&News::Ask {
                id,
                message: message.to_owned(),
                user: user.to_owned(),
                again: attempt > 0,
            });
            answers.recv().ok().flatten()
        };
        match converse(helper, user, cookie, ask) {
            Ok(Verdict::Wrong) => {}
            Ok(verdict) => {
                result = Ok(verdict);
                break;
            }
            Err(e) => {
                result = Err(e);
                break;
            }
        }
    }
    desk.close(id, matches!(result, Ok(Verdict::Right)));
    result
}

#[derive(Debug, PartialEq)]
enum Verdict {
    Right,
    Wrong,
    GivenUp,
}

/// One round with the helper of polkit. It asks on behalf of PAM.
fn converse(
    helper: &str,
    user: &str,
    cookie: &str,
    mut ask: impl FnMut() -> Answer,
) -> Result<Verdict> {
    let mut child = Command::new(helper)
        .arg(user)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .with_context(|| helper.to_owned())?;
    let mut input = child.stdin.take().context("no input")?;
    let output = child.stdout.take().context("no output")?;
    writeln!(input, "{cookie}")?;
    let mut verdict = Verdict::Wrong;
    for line in BufReader::new(output).lines() {
        let line = line?;
        if line.starts_with("PAM_PROMPT") {
            match ask() {
                // A line break would answer the next question as well.
                Some(answer) if !answer.contains(['\n', '\0']) => writeln!(input, "{answer}")?,
                Some(_) => break,
                None => {
                    verdict = Verdict::GivenUp;
                    break;
                }
            }
        } else if line.starts_with("SUCCESS") {
            verdict = Verdict::Right;
            break;
        } else if line.starts_with("FAILURE") {
            break;
        }
    }
    drop(input);
    if verdict == Verdict::GivenUp {
        let _ = child.kill();
    }
    child.wait()?;
    Ok(verdict)
}

/// Registers the agent for this session. The connection has to stay open.
pub fn register(desk: Desk) -> Result<Connection> {
    let session = std::env::var("XDG_SESSION_ID").context("XDG_SESSION_ID")?;
    let connection = zbus::blocking::connection::Builder::system()?
        .serve_at(PATH, Agent { desk })?
        .build()?;
    let subject = (
        "unix-session",
        HashMap::from([("session-id", Value::from(session.as_str()))]),
    );
    let locale = std::env::var("LANG").unwrap_or_default();
    connection
        .call_method(
            Some("org.freedesktop.PolicyKit1"),
            "/org/freedesktop/PolicyKit1/Authority",
            Some("org.freedesktop.PolicyKit1.Authority"),
            "RegisterAuthenticationAgent",
            &(subject, locale, PATH),
        )
        .context("polkit does not take the agent")?;
    Ok(connection)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Behaves like the helper of polkit, the password is `right`.
    fn helper(dir: &tempfile::TempDir) -> String {
        let path = dir.path().join("helper");
        let script = "#!/bin/sh\nread cookie\n[ \"$cookie\" = biscuit ] || exit 2\n\
            echo 'PAM_TEXT_INFO hello'\necho 'PAM_PROMPT_ECHO_OFF Password: '\nread answer\n\
            if [ \"$1:$answer\" = 'me:right' ]; then echo SUCCESS; else echo FAILURE; exit 1; fi\n";
        // Written by another process: a test that starts a program at the same
        // time would keep the file open, and then nobody could run it.
        let written = Command::new("sh")
            .args(["-c", "printf %s \"$1\" > \"$2\" && chmod 755 \"$2\"", "sh"])
            .arg(script)
            .arg(&path)
            .status();
        assert!(written.unwrap().success());
        path.to_string_lossy().into_owned()
    }

    #[test]
    fn talks_to_the_helper_of_polkit() {
        let dir = tempfile::tempdir().unwrap();
        let helper = helper(&dir);
        let round = |answer: Option<&str>| {
            converse(&helper, "me", "biscuit", || answer.map(str::to_owned)).unwrap()
        };
        assert_eq!(round(Some("right")), Verdict::Right);
        assert_eq!(round(Some("wrong")), Verdict::Wrong);
        assert_eq!(round(Some("two\nlines")), Verdict::Wrong);
        assert_eq!(round(None), Verdict::GivenUp);
        assert!(converse("/does/not/exist", "me", "x", || None).is_err());
    }

    #[test]
    fn a_wrong_password_can_be_corrected() {
        let dir = tempfile::tempdir().unwrap();
        let helper = helper(&dir);
        let desk = Desk::default();
        let answers = desk.clone();
        let user = std::thread::spawn(move || {
            for text in ["wrong", "right"] {
                std::thread::sleep(std::time::Duration::from_millis(150));
                answers.answer(1, Some(text.into()));
            }
        });
        let verdict = authenticate(&desk, &helper, "Install", "me", "biscuit").unwrap();
        assert_eq!(verdict, Verdict::Right);
        user.join().unwrap();

        let answers = desk.clone();
        let cancelled = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            answers.cancel("biscuit");
        });
        let verdict = authenticate(&desk, &helper, "Install", "me", "biscuit").unwrap();
        assert_eq!(verdict, Verdict::GivenUp);
        cancelled.join().unwrap();
    }

    #[test]
    fn knows_root() {
        assert_eq!(user_name(0).as_deref(), Some("root"));
        assert_eq!(user_name(u32::MAX), None);
    }
}
