use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    Io { path: PathBuf, source: io::Error },
    Json(serde_json::Error),
    Docker(String),
    Protocol(String),
    Model(String),
    Task(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "cannot access {}: {source}", path.display()),
            Error::Json(source) => write!(f, "model message is not valid JSON: {source}"),
            Error::Docker(detail) => write!(f, "container: {detail}"),
            Error::Protocol(detail) => write!(f, "agent protocol: {detail}"),
            Error::Model(detail) => write!(f, "model: {detail}"),
            Error::Task(detail) => write!(f, "task: {detail}"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Json(source) => Some(source),
            Error::Docker(_) | Error::Protocol(_) | Error::Model(_) | Error::Task(_) => None,
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(source: serde_json::Error) -> Self {
        Error::Json(source)
    }
}
