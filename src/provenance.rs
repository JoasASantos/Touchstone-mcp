//! Provenance store: an index of the sources plus the citation machinery that
//! guarantees every approved claim is traceable back to a concrete span.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::model::{Evidence, Source};
use crate::policy::Action;

/// A traceable citation: a claim, the source it cites, and the exact span.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub claim_id: String,
    pub source_id: String,
    pub offset: usize,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct ProvenanceStore {
    sources: HashMap<String, Source>,
}

impl ProvenanceStore {
    pub fn new(sources: &[Source]) -> Self {
        let sources = sources.iter().map(|s| (s.id.clone(), s.clone())).collect();
        Self { sources }
    }

    /// Whether a source id is known to the store.
    pub fn knows(&self, source_id: &str) -> bool {
        self.sources.contains_key(source_id)
    }

    /// Produce citations for a claim that passed or was flagged. Only evidence
    /// that traces back to a known source becomes a citation; evidence with an
    /// unknown source id is dropped (it is not traceable, so it cannot back an
    /// approval).
    pub fn cite(&self, claim_id: &str, evidence: &[Evidence], action: Action) -> Vec<Citation> {
        if action == Action::Block {
            return Vec::new();
        }
        evidence
            .iter()
            .filter(|e| self.knows(&e.source_id))
            .map(|e| Citation {
                claim_id: claim_id.to_string(),
                source_id: e.source_id.clone(),
                offset: e.offset,
                text: e.text.clone(),
            })
            .collect()
    }

    /// Audit a passed claim: a `Pass` must carry at least one traceable citation
    /// *unless* it was approved by ground truth (an executable gate can pass a
    /// claim with no textual evidence). Returns an error string when a passed
    /// claim is approved on textual grounds yet has no citation.
    pub fn audit_pass(
        &self,
        claim_id: &str,
        citations: &[Citation],
        approved_by_ground_truth: bool,
    ) -> Result<(), String> {
        if approved_by_ground_truth || !citations.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "claim {claim_id} passed without a traceable citation"
            ))
        }
    }
}
