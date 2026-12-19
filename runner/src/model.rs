use crate::Error;
use crate::protocol::{ModelRequest, ModelResponse};

/// A model the host controller can call. Tests use [`ScriptedModel`].
pub trait Model {
    fn respond(&mut self, request: &ModelRequest) -> Result<ModelResponse, Error>;
}

/// Returns fixed responses in order. It opens no network connection.
pub struct ScriptedModel {
    responses: Vec<ModelResponse>,
    requests: Vec<ModelRequest>,
}

impl ScriptedModel {
    pub fn new(responses: Vec<ModelResponse>) -> Self {
        Self {
            responses,
            requests: Vec::new(),
        }
    }

    pub fn requests(&self) -> &[ModelRequest] {
        &self.requests
    }
}

impl Model for ScriptedModel {
    fn respond(&mut self, request: &ModelRequest) -> Result<ModelResponse, Error> {
        self.requests.push(request.clone());
        if self.responses.is_empty() {
            return Err(Error::Model(
                "scripted model has no response left for this turn".to_owned(),
            ));
        }
        Ok(self.responses.remove(0))
    }
}
