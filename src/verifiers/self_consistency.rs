//! Self-consistency: draw N independent samples answering the claim and score
//! by how strongly they agree with it.
//!
//! This signal is about the generator's internal stability, so unlike the other
//! verifiers it does not require bound evidence. Agreement is measured by
//! lexical coverage of the claim by each sample.

use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;

use crate::model::{Claim, Evidence, VerdictPartial};
use crate::text::{coverage, tokens};
use crate::traits::{LlmClient, Verifier};

pub struct SelfConsistency {
    client: Arc<dyn LlmClient>,
    samples: usize,
    /// Coverage above which a sample is counted as "agreeing".
    agree_threshold: f64,
}

impl SelfConsistency {
    pub fn new(client: Arc<dyn LlmClient>, samples: usize) -> Self {
        Self { client, samples: samples.max(1), agree_threshold: 0.5 }
    }
}

#[async_trait]
impl Verifier for SelfConsistency {
    fn name(&self) -> &str {
        "self_consistency"
    }

    async fn verify(&self, claim: &Claim, _evidence: &[Evidence]) -> VerdictPartial {
        let prompt = format!(
            "Answer factually and concisely: is the following true? {}",
            claim.text
        );
        let start = Instant::now();
        let samples = self.client.sample(&prompt, self.samples).await;
        let latency_ms = start.elapsed().as_millis() as u64;

        let claim_tokens = tokens(&claim.text);
        let n = samples.len().max(1) as f64;
        let agreeing = samples
            .iter()
            .filter(|s| coverage(&claim_tokens, &tokens(s)) >= self.agree_threshold)
            .count() as f64;
        let score = agreeing / n;

        VerdictPartial {
            verifier: self.name().to_string(),
            score,
            cost: samples.iter().map(|s| s.split_whitespace().count() as u64).sum(),
            latency_ms,
            dominant: false,
            detail: Some(format!("{agreeing}/{} samples agreed", samples.len())),
        }
        .calibrated()
    }
}
