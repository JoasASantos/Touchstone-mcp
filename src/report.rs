//! Serializable result types returned by the pipeline (and the MCP tools).

use serde::{Deserialize, Serialize};

use crate::model::{Claim, Evidence, Verdict};
use crate::policy::Action;
use crate::provenance::Citation;

/// The verification result for a single claim.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimReport {
    pub claim: Claim,
    pub evidence: Vec<Evidence>,
    pub verdict: Verdict,
    pub action: Action,
}

/// The verification result for a whole response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResponseReport {
    pub claims: Vec<ClaimReport>,
    /// Mean of per-claim scores in `[0, 1]` (0 when there are no claims).
    pub response_score: f64,
    /// The most severe action across claims (the response is only as safe as
    /// its worst claim).
    pub response_action: Action,
    pub citations: Vec<Citation>,
    /// Non-fatal provenance inconsistencies found during auditing.
    pub audit_warnings: Vec<String>,
}
