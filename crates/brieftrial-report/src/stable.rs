use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::hash::{content_hash, is_content_hash};

/// The experimental condition a recording belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Condition {
    Baseline,
    Edited,
    None,
}

/// What the verifier concluded. `Error` means the run itself broke and says
/// nothing about the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Pass,
    Fail,
    Error,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// A field that must hold a content hash holds something else.
    NotAContentHash {
        field: &'static str,
    },
    EmptyTaskRevision,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NotAContentHash { field } => {
                write!(f, "{field} is not a lowercase hex SHA-256 content hash")
            }
            Error::EmptyTaskRevision => f.write_str("task revision is empty"),
        }
    }
}

impl std::error::Error for Error {}

/// The only thing that is hashed. Its fields are exactly the ones listed under
/// "Stable result" in `docs/contract.md`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Unchecked")]
pub struct StableResult {
    /// Commit of the task fixture, which includes the verifier.
    task_revision: String,
    condition: Condition,
    /// Content hash of this condition's context file.
    context_hash: String,
    /// Content hash of the recording.
    recording_id: String,
    outcome: Outcome,
}

impl StableResult {
    pub fn new(
        task_revision: impl Into<String>,
        condition: Condition,
        context_hash: impl Into<String>,
        recording_id: impl Into<String>,
        outcome: Outcome,
    ) -> Result<Self, Error> {
        let task_revision = task_revision.into();
        let context_hash = context_hash.into();
        let recording_id = recording_id.into();
        if task_revision.is_empty() {
            return Err(Error::EmptyTaskRevision);
        }
        if !is_content_hash(&context_hash) {
            return Err(Error::NotAContentHash {
                field: "context_hash",
            });
        }
        if !is_content_hash(&recording_id) {
            return Err(Error::NotAContentHash {
                field: "recording_id",
            });
        }
        Ok(Self {
            task_revision,
            condition,
            context_hash,
            recording_id,
            outcome,
        })
    }

    pub fn task_revision(&self) -> &str {
        &self.task_revision
    }

    pub fn condition(&self) -> Condition {
        self.condition
    }

    pub fn context_hash(&self) -> &str {
        &self.context_hash
    }

    pub fn recording_id(&self) -> &str {
        &self.recording_id
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Canonical JSON: keys sorted, UTF-8, no insignificant whitespace.
    ///
    /// Going through `serde_json::Value` sorts the keys, because its object
    /// type is a sorted map unless the `preserve_order` feature is enabled.
    /// The canonical-form test fails if that ever changes.
    pub fn canonical_json(&self) -> Vec<u8> {
        let value = serde_json::to_value(self).expect("plain strings and enums always serialize");
        debug_assert!(matches!(value, Value::Object(_)));
        serde_json::to_vec(&value).expect("a JSON value always serializes")
    }

    /// SHA-256 over [`canonical_json`](Self::canonical_json), as lowercase hex.
    pub fn hash(&self) -> String {
        content_hash(&self.canonical_json())
    }
}

/// The wire shape of a [`StableResult`]. Reading goes through [`StableResult::new`]
/// so a stored result cannot carry a field the constructor would refuse.
#[derive(Deserialize)]
struct Unchecked {
    task_revision: String,
    condition: Condition,
    context_hash: String,
    recording_id: String,
    outcome: Outcome,
}

impl TryFrom<Unchecked> for StableResult {
    type Error = Error;

    fn try_from(raw: Unchecked) -> Result<Self, Error> {
        Self::new(
            raw.task_revision,
            raw.condition,
            raw.context_hash,
            raw.recording_id,
            raw.outcome,
        )
    }
}
