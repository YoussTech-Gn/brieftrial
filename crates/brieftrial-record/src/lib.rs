//! Captures model exchanges as they happen and stores them as a recording.
//!
//! A recording is a sequence of exchanges. Each exchange keeps the request the
//! model saw and the response it returned. The stored request names the tool
//! call that produced each tool result, so a later replay can tell two calls
//! apart even when their results arrive in a different order.

mod error;
mod format;
mod recorder;
mod store;

pub use error::Error;
pub use format::{
    AgentConfiguration, Exchange, GenerationParameters, Message, Recording, Request, Response,
    ToolCall, ToolDefinition, ToolLink,
};
pub use recorder::Recorder;
pub use store::{load, save};

/// Format name written into every recording file.
pub const FORMAT: &str = "brieftrial-recording";

/// Format version written into every recording file.
pub const VERSION: u32 = 2;

/// Oldest format version this crate still loads.
pub const MIN_VERSION: u32 = 1;
