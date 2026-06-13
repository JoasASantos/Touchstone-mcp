//! Pluggable extension points.
//!
//! Nothing concrete is hardcoded into the pipeline: verifiers, the LLM client
//! and the execution environment are all injected as trait objects. The LLM
//! client and execution env in particular are *not* embedded — the caller owns
//! them, per the design's stack constraints.

use async_trait::async_trait;

use crate::model::{Claim, Evidence, Source, VerdictPartial};

/// Decomposes an LLM output into atomic, verifiable claims.
///
/// Non-factual text (transitions, hedging) must be dropped rather than turned
/// into claims.
pub trait ClaimExtractor: Send + Sync {
    fn extract(&self, output: &str) -> Vec<Claim>;
}

/// Binds claims to zero or more evidence spans drawn from the supplied sources.
///
/// A claim with no binding is left for the pipeline to treat as `Unverified`;
/// the binder never fabricates weak evidence to fill a gap.
pub trait EvidenceBinder: Send + Sync {
    fn bind(&self, claim: &Claim, sources: &[Source]) -> Vec<Evidence>;
}

/// A pluggable verifier. Runs concurrently with its peers.
#[async_trait]
pub trait Verifier: Send + Sync {
    /// Stable name, used as the key in policies and the replay log.
    fn name(&self) -> &str;

    /// Produce a partial verdict for `claim` given its bound `evidence`.
    ///
    /// Implementations should return a calibrated score in `[0, 1]`.
    async fn verify(&self, claim: &Claim, evidence: &[Evidence]) -> VerdictPartial;
}

/// An injected LLM client used by statistical verifiers. Never embedded.
#[async_trait]
pub trait LlmClient: Send + Sync {
    /// Draw `n` independent samples for `prompt` (used by self-consistency).
    async fn sample(&self, prompt: &str, n: usize) -> Vec<String>;

    /// A single constrained judge call returning `(score in [0,1], rationale)`.
    async fn judge(&self, prompt: &str) -> (f64, String);
}

/// The outcome of running an executable assertion against a real environment.
#[derive(Debug, Clone)]
pub struct ExecOutcome {
    /// The binary ground-truth signal: did it pass?
    pub passed: bool,
    pub detail: String,
    pub cost: u64,
    pub latency_ms: u64,
}

/// An injected execution environment that turns claims into binary signals.
///
/// This is domain-specific and supplied by the caller. When it can judge a
/// claim, its verdict is ground truth and dominates statistical verifiers.
#[async_trait]
pub trait ExecEnv: Send + Sync {
    /// Whether this environment can evaluate the given claim.
    fn supports(&self, claim: &Claim) -> bool;

    /// Run the claim's assertion and collect the binary signal.
    async fn run(&self, claim: &Claim) -> ExecOutcome;
}
