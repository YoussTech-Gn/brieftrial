//! Builds the stable result (hashed) and the run record (timing, spend; not hashed).
//!
//! The two are separate types on purpose. [`StableResult`] has only the fields
//! the contract allows into the hash, so nothing about timing, spend or the
//! harness version can reach it. [`RunRecord`] holds those and is never hashed:
//! a newer harness replaying an old recording must reproduce the old hash.

mod hash;
mod record;
mod stable;

pub use hash::{content_hash, is_content_hash};
pub use record::{Report, RunRecord};
pub use stable::{Condition, Error, Outcome, StableResult};
