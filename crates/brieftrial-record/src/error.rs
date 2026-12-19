use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum Error {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    Json {
        path: PathBuf,
        source: serde_json::Error,
    },
    /// The file is not a recording this crate can read.
    Unsupported {
        path: PathBuf,
        detail: String,
    },
    /// The request does not keep a usable link from each tool result to its call.
    InvalidRequest(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "cannot access {}: {source}", path.display()),
            Error::Json { path, source } => {
                write!(
                    f,
                    "recording {} is not valid JSON: {source}",
                    path.display()
                )
            }
            Error::Unsupported { path, detail } => {
                write!(f, "recording {} cannot be read: {detail}", path.display())
            }
            Error::InvalidRequest(detail) => write!(f, "request cannot be recorded: {detail}"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Json { source, .. } => Some(source),
            Error::Unsupported { .. } | Error::InvalidRequest(_) => None,
        }
    }
}
