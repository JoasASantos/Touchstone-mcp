//! Deterministic mock implementations of the injected traits, for tests and
//! examples. These are *not* real verifiers — they let the pipeline be exercised
//! end-to-end without a live LLM or execution environment.

use async_trait::async_trait;

use crate::model::Claim;
use crate::traits::{ExecEnv, ExecOutcome, LlmClient};

/// An LLM client with fixed, deterministic behaviour.
#[derive(Debug, Clone)]
pub struct StaticLlm {
    /// Score returned by every `judge` call.
    pub judge_score: f64,
    /// Samples cycled through to answer `sample` calls.
    pub samples: Vec<String>,
}

impl StaticLlm {
    pub fn new(judge_score: f64, samples: Vec<String>) -> Self {
        Self { judge_score, samples }
    }
}

#[async_trait]
impl LlmClient for StaticLlm {
    async fn sample(&self, _prompt: &str, n: usize) -> Vec<String> {
        if self.samples.is_empty() {
            return vec![String::new(); n];
        }
        (0..n).map(|i| self.samples[i % self.samples.len()].clone()).collect()
    }

    async fn judge(&self, _prompt: &str) -> (f64, String) {
        (self.judge_score, "static judge".to_string())
    }
}

/// An execution environment that supports claims containing `trigger` and
/// passes them iff they also contain `pass_marker`. Stands in for a real
/// ground-truth runner.
#[derive(Debug, Clone)]
pub struct KeywordExec {
    pub trigger: String,
    pub pass_marker: String,
}

impl KeywordExec {
    pub fn new(trigger: impl Into<String>, pass_marker: impl Into<String>) -> Self {
        Self { trigger: trigger.into(), pass_marker: pass_marker.into() }
    }
}

#[async_trait]
impl ExecEnv for KeywordExec {
    fn supports(&self, claim: &Claim) -> bool {
        claim.text.contains(&self.trigger)
    }

    async fn run(&self, claim: &Claim) -> ExecOutcome {
        let passed = claim.text.contains(&self.pass_marker);
        ExecOutcome {
            passed,
            detail: format!("ran assertion; passed={passed}"),
            cost: 1,
            latency_ms: 0,
        }
    }
}
