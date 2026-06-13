//! Executable gate: run the claim against a real environment and collect a
//! binary signal. When the environment can judge the claim this partial is
//! marked `dominant`, so the aggregator lets it override every statistical
//! verifier — executable ground truth beats NLI or LLM votes.

use std::sync::Arc;

use async_trait::async_trait;

use crate::model::{Claim, Evidence, VerdictPartial};
use crate::traits::{ExecEnv, Verifier};

pub struct ExecutableGate {
    env: Arc<dyn ExecEnv>,
}

impl ExecutableGate {
    pub fn new(env: Arc<dyn ExecEnv>) -> Self {
        Self { env }
    }
}

#[async_trait]
impl Verifier for ExecutableGate {
    fn name(&self) -> &str {
        "executable_gate"
    }

    async fn verify(&self, claim: &Claim, _evidence: &[Evidence]) -> VerdictPartial {
        // Not every claim is executable; when it isn't we abstain (non-dominant,
        // score 0) so statistical verifiers decide instead.
        if !self.env.supports(claim) {
            return VerdictPartial {
                verifier: self.name().to_string(),
                score: 0.0,
                cost: 0,
                latency_ms: 0,
                dominant: false,
                detail: Some("claim not executable in this environment".to_string()),
            };
        }

        let outcome = self.env.run(claim).await;
        VerdictPartial {
            verifier: self.name().to_string(),
            score: if outcome.passed { 1.0 } else { 0.0 },
            cost: outcome.cost,
            latency_ms: outcome.latency_ms,
            // Ground truth: dominate the aggregation.
            dominant: true,
            detail: Some(outcome.detail),
        }
    }
}
