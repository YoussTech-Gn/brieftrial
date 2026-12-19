use std::path::{Path, PathBuf};

use crate::Error;
use crate::format::{Exchange, Recording, Request, Response};
use crate::store::{load, save};

/// Appends exchanges to one recording file as they happen.
pub struct Recorder {
    path: PathBuf,
    recording: Recording,
}

impl Recorder {
    /// Starts a new recording. An existing file at `path` is replaced on the first append.
    pub fn create(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            recording: Recording::new(),
        }
    }

    /// Continues a recording that is already on disk.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, Error> {
        let path = path.into();
        let recording = load(&path)?;
        Ok(Self { path, recording })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn recording(&self) -> &Recording {
        &self.recording
    }

    /// Stores one exchange and writes the recording before returning.
    pub fn record(&mut self, request: Request, response: Response) -> Result<(), Error> {
        request.validate()?;
        self.recording
            .exchanges
            .push(Exchange { request, response });
        save(&self.path, &self.recording)
    }
}
