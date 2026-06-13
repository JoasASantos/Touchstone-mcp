//! Core data model for the verification layer.
//!
//! Identifiers are derived from content hashes so that the same input always
//! produces the same id — a precondition for the deterministic audit replay
//! required by the design (`Determinismo de auditoria`).

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// A stable, content-derived identifier.
pub type Id = String;

/// Compute a short, deterministic id from a prefix and content.
///
/// Deterministic on purpose: random ids (uuid/rand) would break audit replay,
/// so ids are a function of the content they name.
pub fn content_id(prefix: &str, content: &str) -> Id {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{prefix}_{hex}")
}

/// A reference to a half-open `[start, end)` char range in the original output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpanRef {
    pub start: usize,
    pub end: usize,
}

/// An atomic, independently verifiable assertion extracted from an LLM output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub id: Id,
    pub text: String,
    /// Where in the original output this claim came from (may be empty when the
    /// claim was supplied directly rather than extracted).
    pub span_refs: Vec<SpanRef>,
}

impl Claim {
    /// Build a claim with a content-derived id.
    pub fn new(text: impl Into<String>, span_refs: Vec<SpanRef>) -> Self {
        let text = text.into();
        let id = content_id("claim", &text);
        Self { id, text, span_refs }
    }
}

/// A source document that evidence may be drawn from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub text: String,
}

/// A span of evidence bound to a claim, carrying full provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub source_id: String,
    /// Char offset of the evidence span within its source.
    pub offset: usize,
    pub text: String,
}

/// One verifier's partial judgment of a single claim.
///
/// Every partial records its own cost and latency so the aggregator and the
/// replay log can reason about the price of each signal.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerdictPartial {
    pub verifier: String,
    /// Calibrated confidence the claim is supported, in `[0, 1]`.
    pub score: f64,
    /// Abstract cost units (e.g. tokens) spent producing this partial.
    pub cost: u64,
    pub latency_ms: u64,
    /// When true this partial is ground truth and overrides statistical signals
    /// during aggregation (e.g. an `ExecutableGate` result).
    pub dominant: bool,
    pub detail: Option<String>,
}

impl VerdictPartial {
    /// Clamp `score` into `[0, 1]` so a misbehaving verifier cannot poison
    /// aggregation with out-of-range values.
    pub fn calibrated(mut self) -> Self {
        self.score = self.score.clamp(0.0, 1.0);
        self
    }
}

/// Final support status of a claim.
///
/// `Unverified` is the default for anything not positively supported — an
/// unbound or weakly supported claim is never silently treated as true.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Positively supported by evidence (or by dominant ground truth).
    Verified,
    /// Not supported. The safe default.
    Unverified,
    /// Actively contradicted (e.g. dominant gate failed).
    Refuted,
}

/// The aggregated verdict for one claim.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub claim_id: Id,
    /// Aggregated confidence in `[0, 1]`.
    pub score: f64,
    pub status: Status,
    pub reasons: Vec<String>,
    /// The raw per-verifier signals this verdict was built from.
    pub partials: Vec<VerdictPartial>,
}
