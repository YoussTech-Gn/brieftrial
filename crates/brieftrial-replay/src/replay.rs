use std::path::Path;

use brieftrial_record::{Recording, Request, Response};

use crate::compare::first_difference;
use crate::error::{Error, Mismatch};

/// Serves one recording, turn by turn, in recorded order.
pub struct Replay {
    recording: Recording,
    next: usize,
    stopped: Option<Mismatch>,
}

/// A recorded tool result, attached to the call it answers.
#[derive(Debug, PartialEq, Eq)]
pub struct RecordedResult<'a> {
    pub call_id: &'a str,
    pub content: &'a str,
}

/// What replay hands back for one matched turn.
#[derive(Debug)]
pub struct Served<'a> {
    pub response: &'a Response,
    /// Results recorded for this response's tool calls, in call order. A call
    /// the recording never answered (the run ended first) is absent. They come
    /// from the next recorded request and are matched by call id, so the order
    /// in which the tools finished does not matter.
    pub tool_results: Vec<RecordedResult<'a>>,
}

impl Replay {
    pub fn new(recording: Recording) -> Result<Self, Error> {
        for exchange in &recording.exchanges {
            exchange.request.validate().map_err(Error::Invalid)?;
        }
        Ok(Self {
            recording,
            next: 0,
            stopped: None,
        })
    }

    pub fn open(path: &Path) -> Result<Self, Error> {
        Self::new(brieftrial_record::load(path).map_err(Error::Load)?)
    }

    /// Turns not yet served. A run that ends with turns remaining did less
    /// than the recording did; the caller decides whether that matters.
    pub fn remaining(&self) -> usize {
        self.recording.exchanges.len() - self.next
    }

    /// Checks `request` against the next recorded turn and, if it matches,
    /// returns the recorded response and tool results.
    ///
    /// After a mismatch every call returns that same mismatch.
    pub fn serve(&mut self, request: &Request) -> Result<Served<'_>, Error> {
        if let Some(mismatch) = &self.stopped {
            return Err(Error::Mismatch(mismatch.clone()));
        }
        request.validate().map_err(Error::Invalid)?;

        let turn = self.next;
        let Some(recorded) = self.recording.exchanges.get(turn) else {
            return Err(Error::Exhausted { turn });
        };
        if let Some(mismatch) = first_difference(turn, &recorded.request, request) {
            self.stopped = Some(mismatch.clone());
            return Err(Error::Mismatch(mismatch));
        }
        self.next += 1;

        let response = &recorded.response;
        let following = self.recording.exchanges.get(turn + 1).map(|e| &e.request);
        let tool_results = response
            .tool_calls
            .iter()
            .filter_map(|call| {
                let link = following?
                    .tool_links
                    .iter()
                    .find(|l| l.call_id == call.id)?;
                Some(RecordedResult {
                    call_id: &call.id,
                    content: link.result.as_deref()?,
                })
            })
            .collect();
        Ok(Served {
            response,
            tool_results,
        })
    }
}
