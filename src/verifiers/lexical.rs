//! The trivial verifier: lexical coverage of the claim by its bound evidence.
//!
//! It needs no external services, so it closes the pipeline end-to-end on its
//! own. With no evidence it scores 0 — an unsupported claim is never nudged
//! toward "true".

use async_trait::async_trait;

use crate::model::{Claim, Evidence, VerdictPartial};
use crate::text::{coverage, tokens};
use crate::traits::Verifier;

#[derive(Debug, Default, Clone)]
pub struct LexicalVerifier;

impl LexicalVerifier {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait]
impl Verifier for LexicalVerifier {
    fn name(&self) -> &str {
        "lexical_overlap"
    }

    async fn verify(&self, claim: &Claim, evidence: &[Evidence]) -> VerdictPartial {
        let claim_tokens = tokens(&claim.text);
        // Best coverage across the bound spans.
        let score = evidence
            .iter()
            .map(|e| coverage(&claim_tokens, &tokens(&e.text)))
            .fold(0.0_f64, f64::max);

        let detail = if evidence.is_empty() {
            Some("no evidence bound; unsupported".to_string())
        } else {
            Some(format!("max token coverage over {} span(s)", evidence.len()))
        };

        VerdictPartial {
            verifier: self.name().to_string(),
            score,
            cost: 0,
            latency_ms: 0,
            dominant: false,
            detail,
        }
        .calibrated()
    }
}
