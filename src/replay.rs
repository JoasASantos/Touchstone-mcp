//! Replay log: every verifier call is recorded with its input, the partial it
//! produced, and its cost. The log serializes to JSON so any decision can be
//! re-derived from it for debugging and audit (`Determinismo de auditoria`).

use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::model::{Evidence, VerdictPartial};

/// One recorded verifier invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayEntry {
    pub claim_id: String,
    pub claim_text: String,
    pub verifier: String,
    /// The evidence the verifier saw — enough to re-run it deterministically.
    pub evidence: Vec<Evidence>,
    pub partial: VerdictPartial,
}

/// Append-only, thread-safe log shared across concurrent verifier tasks.
#[derive(Debug, Default)]
pub struct ReplayLog {
    entries: Mutex<Vec<ReplayEntry>>,
}

impl ReplayLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&self, entry: ReplayEntry) {
        // Poisoned lock only on panic-in-critical-section; recover and continue.
        let mut guard = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        guard.push(entry);
    }

    /// Snapshot of all entries recorded so far.
    pub fn entries(&self) -> Vec<ReplayEntry> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Serialize the whole log to pretty JSON for archival.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(&self.entries())
    }

    pub fn len(&self) -> usize {
        self.entries.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
