//! Combines per-verifier partials into one [`Verdict`] per claim.
//!
//! Policy is configurable, but with one hard rule: a `dominant` partial (an
//! executable ground-truth signal) overrides everything else. Absent that, the
//! score is a weighted mean of the statistical signals.

use std::collections::HashMap;

use crate::model::{Status, Verdict, VerdictPartial};

#[derive(Debug, Clone, Default)]
pub struct Aggregator {
    /// Per-verifier weights for the statistical mean. Missing → weight 1.0.
    weights: HashMap<String, f64>,
}

impl Aggregator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set a weight for a verifier's contribution to the statistical mean.
    pub fn with_weight(mut self, verifier: impl Into<String>, weight: f64) -> Self {
        self.weights.insert(verifier.into(), weight.max(0.0));
        self
    }

    fn weight_of(&self, verifier: &str) -> f64 {
        *self.weights.get(verifier).unwrap_or(&1.0)
    }

    /// Aggregate `partials` for `claim_id`.
    ///
    /// Sets a provisional [`Status`]: `Verified`/`Refuted` only when a dominant
    /// signal is present; otherwise `Unverified`, leaving the score for the
    /// policy gate to threshold. The safe default is never "verified".
    pub fn aggregate(&self, claim_id: &str, partials: Vec<VerdictPartial>) -> Verdict {
        // Dominant override (executable ground truth wins).
        if let Some(dom) = partials.iter().find(|p| p.dominant) {
            let status = if dom.score >= 0.5 { Status::Verified } else { Status::Refuted };
            let reason = format!(
                "dominant override by '{}' (score {:.2})",
                dom.verifier, dom.score
            );
            return Verdict {
                claim_id: claim_id.to_string(),
                score: dom.score,
                status,
                reasons: vec![reason],
                partials,
            };
        }

        if partials.is_empty() {
            return Verdict {
                claim_id: claim_id.to_string(),
                score: 0.0,
                status: Status::Unverified,
                reasons: vec!["no verifier produced a verdict".to_string()],
                partials,
            };
        }

        let mut wsum = 0.0;
        let mut acc = 0.0;
        let mut reasons = Vec::new();
        for p in &partials {
            let w = self.weight_of(&p.verifier);
            wsum += w;
            acc += w * p.score;
            reasons.push(format!("{}={:.2} (w={:.1})", p.verifier, p.score, w));
        }
        let score = if wsum > 0.0 { acc / wsum } else { 0.0 };

        Verdict {
            claim_id: claim_id.to_string(),
            score,
            // Provisional: the policy gate promotes to Verified above threshold.
            status: Status::Unverified,
            reasons,
            partials,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn partial(name: &str, score: f64, dominant: bool) -> VerdictPartial {
        VerdictPartial {
            verifier: name.into(),
            score,
            cost: 0,
            latency_ms: 0,
            dominant,
            detail: None,
        }
    }

    #[test]
    fn dominant_overrides_statistical() {
        let agg = Aggregator::new();
        let v = agg.aggregate(
            "c1",
            vec![partial("lexical_overlap", 0.95, false), partial("executable_gate", 0.0, true)],
        );
        assert_eq!(v.status, Status::Refuted);
        assert_eq!(v.score, 0.0);
    }

    #[test]
    fn weighted_mean_without_dominant() {
        let agg = Aggregator::new().with_weight("a", 3.0).with_weight("b", 1.0);
        let v = agg.aggregate("c1", vec![partial("a", 1.0, false), partial("b", 0.0, false)]);
        assert!((v.score - 0.75).abs() < 1e-9);
        assert_eq!(v.status, Status::Unverified);
    }
}
