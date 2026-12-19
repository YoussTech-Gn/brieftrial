//! Runs one task in an isolated container.
//!
//! The model loop stays on the host. The container sees the task workspace and a
//! socket to the controller, and nothing else from the host. The verifier is not
//! mounted.

mod container;
mod controller;
mod error;
mod model;
pub mod protocol;
mod verify;

pub use container::{Container, list_visible_files};
pub use controller::{RunOutcome, Task, prepare_workspace, run_task};
pub use error::Error;
pub use model::{Model, ScriptedModel};
pub use protocol::{Message, ModelRequest, ModelResponse, ToolCall};
pub use verify::{Verification, apply_and_verify};

/// Model-access path recorded for this runner.
pub const MODEL_ACCESS: &str = "host-side controller";

/// Image used for the isolated task container.
pub const IMAGE: &str = "alpine:3.21";
