use std::io;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The caller passed a value that is out of range or malformed.
    #[error("{0}")]
    Invalid(String),
    /// The requested entry does not exist.
    #[error("{0}")]
    NotFound(String),
    /// Something else has to end first.
    #[error("{0}")]
    Busy(String),
    /// This machine lacks the hardware or kernel interface.
    #[error("{0}")]
    Unsupported(String),
    #[error("journal: {0}")]
    Journal(#[from] rusqlite::Error),
    #[error("encoding: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("{0}")]
    Failed(String),
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    /// Adds the path to an I/O error, which the standard library leaves out.
    pub fn io(path: &std::path::Path, source: io::Error) -> Self {
        Self::Io(io::Error::new(
            source.kind(),
            format!("{}: {source}", path.display()),
        ))
    }
}
