//! The verification pipeline: extract → bind → verify (concurrently) →
//! aggregate → gate → cite → log.
//!
//! Verifiers run in parallel per claim via a tokio [`JoinSet`]; the partials are
//! then sorted by verifier name before aggregation so the result — and the
//! replay log ordering used downstream — is deterministic regardless of which
//! task finished first.

use std::sync::Arc;

use tokio::task::JoinSet;

use crate::aggregator::Aggregator;
use crate::binder::LexicalBinder;
use crate::error::{Result, TouchstoneError};
use crate::extractor::HeuristicExtractor;
use crate::model::{Claim, Evidence, Source};
use crate::policy::{Action, PolicyGate};
use crate::provenance::{Citation, ProvenanceStore};
use crate::replay::{ReplayEntry, ReplayLog};
use crate::report::{ClaimReport, ResponseReport};
use crate::traits::{ClaimExtractor, EvidenceBinder, Verifier};

/// A fully assembled verification pipeline. Build one with [`PipelineBuilder`].
pub struct VerificationPipeline {
    extractor: Box<dyn ClaimExtractor>,
    binder: Box<dyn EvidenceBinder>,
    verifiers: Vec<Arc<dyn Verifier>>,
    aggregator: Aggregator,
    policy: PolicyGate,
    log: Arc<ReplayLog>,
}

impl VerificationPipeline {
    pub fn builder() -> PipelineBuilder {
        PipelineBuilder::default()
    }

    /// The shared replay log; serialize it for audit with `.to_json()`.
    pub fn replay_log(&self) -> Arc<ReplayLog> {
        Arc::clone(&self.log)
    }

    /// Verify a raw LLM output against its sources.
    pub async fn verify_response(&self, output: &str, sources: &[Source]) -> Result<ResponseReport> {
        let claims = self.extractor.extract(output);
        self.verify_claims(&claims, sources).await
    }

    /// Verify a pre-extracted list of claims against sources.
    pub async fn verify_claims(&self, claims: &[Claim], sources: &[Source]) -> Result<ResponseReport> {
        if self.verifiers.is_empty() {
            return Err(TouchstoneError::NoVerifiers);
        }
        let provenance = ProvenanceStore::new(sources);

        let mut reports = Vec::with_capacity(claims.len());
        let mut citations: Vec<Citation> = Vec::new();
        let mut audit_warnings: Vec<String> = Vec::new();

        for claim in claims {
            let evidence = self.bind(claim, sources);
            let partials = self.run_verifiers(claim, &evidence).await;

            let verdict = self.aggregator.aggregate(&claim.id, partials);
            let approved_by_ground_truth = verdict
                .partials
                .iter()
                .any(|p| p.dominant && p.score >= 0.5);

            let decision = self.policy.decide(verdict);

            let claim_citations = provenance.cite(&claim.id, &evidence, decision.action);
            if decision.action == Action::Pass
                && let Err(w) =
                    provenance.audit_pass(&claim.id, &claim_citations, approved_by_ground_truth)
            {
                audit_warnings.push(w);
            }
            citations.extend(claim_citations);

            reports.push(ClaimReport {
                claim: claim.clone(),
                evidence,
                verdict: decision.verdict,
                action: decision.action,
            });
        }

        let response_score = if reports.is_empty() {
            0.0
        } else {
            reports.iter().map(|r| r.verdict.score).sum::<f64>() / reports.len() as f64
        };
        let response_action = reports
            .iter()
            .map(|r| r.action)
            .fold(Action::Pass, Action::worst);

        Ok(ResponseReport {
            claims: reports,
            response_score,
            response_action,
            citations,
            audit_warnings,
        })
    }

    /// Bind a claim to evidence (exposed for the `ground.bind` MCP tool).
    pub fn bind(&self, claim: &Claim, sources: &[Source]) -> Vec<Evidence> {
        self.binder.bind(claim, sources)
    }

    /// Run all verifiers concurrently for one claim, recording each call to the
    /// replay log. Partials are returned sorted by verifier name for
    /// determinism.
    async fn run_verifiers(&self, claim: &Claim, evidence: &[Evidence]) -> Vec<crate::model::VerdictPartial> {
        let mut set: JoinSet<ReplayEntry> = JoinSet::new();
        for verifier in &self.verifiers {
            let verifier = Arc::clone(verifier);
            let claim = claim.clone();
            let evidence = evidence.to_vec();
            set.spawn(async move {
                let partial = verifier.verify(&claim, &evidence).await;
                ReplayEntry {
                    claim_id: claim.id.clone(),
                    claim_text: claim.text.clone(),
                    verifier: verifier.name().to_string(),
                    evidence,
                    partial,
                }
            });
        }

        let mut partials = Vec::with_capacity(self.verifiers.len());
        while let Some(joined) = set.join_next().await {
            // A panicking verifier must not take down the pipeline; skip it.
            if let Ok(entry) = joined {
                self.log.record(entry.clone());
                partials.push(entry.partial);
            }
        }
        partials.sort_by(|a, b| a.verifier.cmp(&b.verifier));
        partials
    }
}

/// Builder for [`VerificationPipeline`]. Defaults to the heuristic extractor and
/// lexical binder; verifiers must be added explicitly (none are hardcoded).
pub struct PipelineBuilder {
    extractor: Box<dyn ClaimExtractor>,
    binder: Box<dyn EvidenceBinder>,
    verifiers: Vec<Arc<dyn Verifier>>,
    aggregator: Aggregator,
    policy: PolicyGate,
}

impl Default for PipelineBuilder {
    fn default() -> Self {
        Self {
            extractor: Box::new(HeuristicExtractor::new()),
            binder: Box::new(LexicalBinder::default()),
            verifiers: Vec::new(),
            aggregator: Aggregator::new(),
            policy: PolicyGate::default(),
        }
    }
}

impl PipelineBuilder {
    pub fn extractor(mut self, e: Box<dyn ClaimExtractor>) -> Self {
        self.extractor = e;
        self
    }

    pub fn binder(mut self, b: Box<dyn EvidenceBinder>) -> Self {
        self.binder = b;
        self
    }

    pub fn verifier(mut self, v: Arc<dyn Verifier>) -> Self {
        self.verifiers.push(v);
        self
    }

    pub fn aggregator(mut self, a: Aggregator) -> Self {
        self.aggregator = a;
        self
    }

    pub fn policy(mut self, p: PolicyGate) -> Self {
        self.policy = p;
        self
    }

    pub fn build(self) -> VerificationPipeline {
        VerificationPipeline {
            extractor: self.extractor,
            binder: self.binder,
            verifiers: self.verifiers,
            aggregator: self.aggregator,
            policy: self.policy,
            log: Arc::new(ReplayLog::new()),
        }
    }
}
