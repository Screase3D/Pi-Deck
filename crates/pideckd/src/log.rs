//! Tells the journal how urgent a line is. Without the prefix everything on
//! standard error counts as information, and nobody finds the warnings.

use std::io::Write;

use tracing::{Level, Metadata};
use tracing_subscriber::fmt::MakeWriter;

/// Holds whether the journal listens.
pub struct Priorities(pub bool);

pub struct Line(Option<u8>);

impl<'a> MakeWriter<'a> for Priorities {
    type Writer = Line;

    fn make_writer(&'a self) -> Line {
        Line(None)
    }

    fn make_writer_for(&'a self, meta: &Metadata<'_>) -> Line {
        Line(self.0.then(|| priority(*meta.level())))
    }
}

/// The numbers of syslog, see `sd-daemon(3)`.
fn priority(level: Level) -> u8 {
    match level {
        Level::ERROR => 3,
        Level::WARN => 4,
        Level::INFO => 6,
        _ => 7,
    }
}

fn mark(priority: u8, text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 3);
    for line in text.split_inclusive(|b| *b == b'\n') {
        out.extend_from_slice(format!("<{priority}>").as_bytes());
        out.extend_from_slice(line);
    }
    out
}

impl Write for Line {
    /// Gets a whole event at once and passes it on at once, so that lines of
    /// several threads do not mix.
    fn write(&mut self, text: &[u8]) -> std::io::Result<usize> {
        match self.0 {
            Some(priority) => std::io::stderr().write_all(&mark(priority, text))?,
            None => std::io::stderr().write_all(text)?,
        }
        Ok(text.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stderr().flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_every_line() {
        assert_eq!(mark(priority(Level::WARN), b"a\nb\n"), b"<4>a\n<4>b\n");
        assert_eq!(priority(Level::INFO), 6);
    }
}
