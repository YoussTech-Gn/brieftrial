use serde::{Deserialize, Serialize};

use crate::stable::StableResult;

/// What one replay cost and when it ran. Two correct replays of one recording
/// differ here, which is why none of it is hashed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    pub wall_time_ms: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    /// Whole micro-US-dollars, so sums stay exact.
    pub spend_micro_usd: u64,
    /// Supplied by the caller (RFC 3339). This crate reads no clock.
    pub started_at: String,
    pub finished_at: String,
    pub harness_version: String,
}

/// A stable result next to the run record of the replay that produced it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub stable: StableResult,
    pub run: RunRecord,
}

impl Report {
    /// The hash of the stable part only.
    pub fn stable_hash(&self) -> String {
        self.stable.hash()
    }
}
