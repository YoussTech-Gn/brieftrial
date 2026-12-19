//! Serves a recording back to the agent and stops at the first divergent turn.
//! The stable result and the run record are built elsewhere (task BB-4).
//!
//! Replay hands out recorded model responses and the tool results recorded for
//! them. It never runs a tool and never opens a connection, so tool output
//! cannot vary between replays.
//!
//! A request matches the recorded one when the fields named in
//! `docs/contract.md` are equal. Two things in that list are not covered yet,
//! because the recording does not store them (task BB-2b):
//!
//! - generation parameters: a change in temperature or similar is not detected;
//! - the agent configuration is not part of a request and is not compared here.
//!
//! Request IDs and harness timestamps are not fields of [`bb_record::Request`],
//! so they take no part in matching. They are the only fields the contract
//! ignores, so two others are compared on purpose:
//!
//! - tool definition order, because the tools are part of what the model is
//!   shown and their order can change its answer;
//! - tool call IDs, because the model creates them, not the harness. Replay
//!   serves the recorded response, so a faithful agent sends the same IDs back.

mod compare;
mod error;
mod replay;

pub use compare::Field;
pub use error::{Error, Mismatch};
pub use replay::{RecordedResult, Replay, Served};
