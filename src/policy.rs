//! Policy gate: turns a [`Verdict`]'s score and status into an [`Action`], and
//! finalizes the claim status. Thresholds are configurable. The output keeps a
//! per-claim reason, not just a boolean.

use serde::{Deserialize, Serialize};

use crate::model::{Status, Verdict};

/// What the gate decides to do with a claim (or a whole response).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Supported — let it through.
    Pass,
    /// Annotate but do not reject.
    Flag,
    /// Reject.
    Block,
}

impl Action {
    /// Severity ordering used to roll claim actions up to a response action.
    fn severity(self) -> u8 {
        match self {
            Action::Pass => 0,
            Action::Flag => 1,
            Action::Block => 2,
        }
    }

    /// The more severe of two actions.
    pub fn worst(self, other: Action) -> Action {
        if other.severity() > self.severity() { other } else { self }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PolicyGate {
    /// At/above this score a claim passes (and becomes `Verified`).
    pub pass_threshold: f64,
    /// At/above this (but below pass) a claim is flagged; below it, blocked.
    pub flag_threshold: f64,
}

impl Default for PolicyGate {
    fn default() -> Self {
        Self { pass_threshold: 0.7, flag_threshold: 0.4 }
    }
}

/// The gate's decision for one claim: a finalized verdict plus an action.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimDecision {
    pub verdict: Verdict,
    pub action: Action,
}

impl PolicyGate {
    pub fn new(pass_threshold: f64, flag_threshold: f64) -> Self {
        Self { pass_threshold, flag_threshold }
    }

    /// Decide on a single claim, mutating the verdict's status to its final
    /// value and attaching the chosen action.
    pub fn decide(&self, mut verdict: Verdict) -> ClaimDecision {
        // A dominant signal already settled the status; honor it directly.
        let action = match verdict.status {
            Status::Verified => Action::Pass,
            Status::Refuted => {
                verdict.reasons.push("blocked: refuted by ground truth".into());
                Action::Block
            }
            Status::Unverified => {
                if verdict.score >= self.pass_threshold {
                    verdict.status = Status::Verified;
                    verdict.reasons.push(format!(
                        "pass: score {:.2} >= {:.2}",
                        verdict.score, self.pass_threshold
                    ));
                    Action::Pass
                } else if verdict.score >= self.flag_threshold {
                    verdict.reasons.push(format!(
                        "flag: {:.2} in [{:.2},{:.2})",
                        verdict.score, self.flag_threshold, self.pass_threshold
                    ));
                    Action::Flag
                } else {
                    verdict.reasons.push(format!(
                        "block: score {:.2} < {:.2}",
                        verdict.score, self.flag_threshold
                    ));
                    Action::Block
                }
            }
        };
        ClaimDecision { verdict, action }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Verdict;

    fn verdict(score: f64, status: Status) -> Verdict {
        Verdict { claim_id: "c".into(), score, status, reasons: vec![], partials: vec![] }
    }

    #[test]
    fn thresholds_map_to_actions() {
        let g = PolicyGate::default();
        assert_eq!(g.decide(verdict(0.9, Status::Unverified)).action, Action::Pass);
        assert_eq!(g.decide(verdict(0.5, Status::Unverified)).action, Action::Flag);
        assert_eq!(g.decide(verdict(0.1, Status::Unverified)).action, Action::Block);
    }

    #[test]
    fn refuted_always_blocks() {
        let g = PolicyGate::default();
        let d = g.decide(verdict(0.99, Status::Refuted));
        assert_eq!(d.action, Action::Block);
    }
}
