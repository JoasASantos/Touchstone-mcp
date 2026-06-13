//! Grounded entailment: is the claim entailed by its bound evidence?
//!
//! Delegates the judgment to an injected [`LlmClient`] (an NLI model or a
//! constrained LLM judge). With no evidence it returns 0 without calling the
//! client — there is nothing to be entailed by.

use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;

use crate::model::{Claim, Evidence, VerdictPartial};
use crate::traits::{LlmClient, Verifier};

pub struct GroundedEntailment {
    client: Arc<dyn LlmClient>,
}

impl GroundedEntailment {
    pub fn new(client: Arc<dyn LlmClient>) -> Self {
        Self { client }
    }

    fn build_prompt(claim: &Claim, evidence: &[Evidence]) -> String {
        let mut p = String::from(
            "You are a strict entailment judge. Given EVIDENCE and a CLAIM, \
             answer only with a probability in [0,1] that the EVIDENCE entails \
             the CLAIM. Do not use outside knowledge.\n\nEVIDENCE:\n",
        );
        for e in evidence {
            p.push_str(&format!("- [{}@{}] {}\n", e.source_id, e.offset, e.text));
        }
        p.push_str(&format!("\nCLAIM: {}\n", claim.text));
        p
    }
}

#[async_trait]
impl Verifier for GroundedEntailment {
    fn name(&self) -> &str {
        "grounded_entailment"
    }

    async fn verify(&self, claim: &Claim, evidence: &[Evidence]) -> VerdictPartial {
        if evidence.is_empty() {
            return VerdictPartial {
                verifier: self.name().to_string(),
                score: 0.0,
                cost: 0,
                latency_ms: 0,
                dominant: false,
                detail: Some("no evidence to entail from".to_string()),
            };
        }

        let prompt = Self::build_prompt(claim, evidence);
        let start = Instant::now();
        let (score, rationale) = self.client.judge(&prompt).await;
        let latency_ms = start.elapsed().as_millis() as u64;

        VerdictPartial {
            verifier: self.name().to_string(),
            score,
            // Rough token-based cost proxy for the prompt we sent.
            cost: prompt.split_whitespace().count() as u64,
            latency_ms,
            dominant: false,
            detail: Some(rationale),
        }
        .calibrated()
    }
}
