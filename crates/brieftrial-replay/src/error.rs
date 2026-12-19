use std::error::Error as StdError;
use std::fmt;

use crate::compare::Field;

/// The first point where a request differs from the recorded one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mismatch {
    /// Zero-based index of the divergent turn in the recording.
    pub turn: usize,
    /// The contract field that differed. When several differ, the first in
    /// contract order is named.
    pub field: Field,
    /// Where inside the field the difference is (a message index or a call id).
    /// It never repeats recorded or requested text, which may be a prompt.
    pub location: String,
}

impl fmt::Display for Mismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "replay stopped at turn {}: {} differs ({})",
            self.turn, self.field, self.location
        )
    }
}

#[derive(Debug)]
pub enum Error {
    /// The request diverged from the recording. Every later call returns the
    /// same mismatch, because nothing after a divergent turn is meaningful.
    Mismatch(Mismatch),
    /// The agent asked for a turn the recording does not have.
    Exhausted { turn: usize },
    /// The request or the recording is internally inconsistent, for example a
    /// tool result that names no call. Replay does not advance.
    Invalid(brieftrial_record::Error),
    /// Reading the recording failed.
    Load(brieftrial_record::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Mismatch(mismatch) => mismatch.fmt(f),
            Error::Exhausted { turn } => write!(
                f,
                "replay stopped at turn {turn}: the recording has no such turn"
            ),
            Error::Invalid(source) => write!(f, "{source}"),
            Error::Load(source) => write!(f, "{source}"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Error::Invalid(source) | Error::Load(source) => Some(source),
            Error::Mismatch(_) | Error::Exhausted { .. } => None,
        }
    }
}
