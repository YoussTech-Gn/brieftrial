use std::path::{Path, PathBuf};

use crate::Error;
use crate::format::{
    AgentConfiguration, Exchange, GenerationParameters, Recording, Request, Response,
};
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

    /// Stores the run metadata and writes the recording before returning.
    pub fn set_run(
        &mut self,
        model: impl Into<String>,
        generation_parameters: GenerationParameters,
        agent_configuration: AgentConfiguration,
    ) -> Result<(), Error> {
        self.recording.model = model.into();
        self.recording.generation_parameters = generation_parameters;
        self.recording.agent_configuration = agent_configuration;
        save(&self.path, &self.recording)
    }

    /// Stores the final patch and writes the recording before returning.
    pub fn set_final_patch(&mut self, patch: impl Into<String>) -> Result<(), Error> {
        self.recording.final_patch = patch.into();
        save(&self.path, &self.recording)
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
