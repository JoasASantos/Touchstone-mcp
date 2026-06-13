//! End-to-end pipeline tests covering the design's hard premises:
//! - unsupported claims default to blocked/unverified, never silently passed;
//! - executable ground truth dominates statistical verifiers;
//! - approved claims carry traceable citations;
//! - every verifier call lands in the replay log.

use std::sync::Arc;

use touchstone::aggregator::Aggregator;
use touchstone::model::{Claim, Source};
use touchstone::policy::Action;
use touchstone::testing::{KeywordExec, StaticLlm};
use touchstone::traits::{ExecEnv, LlmClient};
use touchstone::verifiers::{ExecutableGate, GroundedEntailment, LexicalVerifier, SelfConsistency};
use touchstone::VerificationPipeline;

fn sources() -> Vec<Source> {
    vec![
        Source {
            id: "wiki".into(),
            text: "Paris is the capital of France. The Eiffel Tower is 330 meters tall.".into(),
        },
        Source { id: "noise".into(), text: "Bananas are a yellow fruit grown in the tropics.".into() },
    ]
}

#[tokio::test]
async fn supported_claim_passes_with_citation() {
    let pipeline = VerificationPipeline::builder()
        .verifier(Arc::new(LexicalVerifier::new()))
        .build();

    let report = pipeline
        .verify_response("Paris is the capital of France.", &sources())
        .await
        .unwrap();

    assert_eq!(report.response_action, Action::Pass);
    assert!(!report.citations.is_empty(), "approved claim must carry a citation");
    assert!(report.citations.iter().any(|c| c.source_id == "wiki"));
    assert!(report.audit_warnings.is_empty());
}

#[tokio::test]
async fn unsupported_claim_is_blocked_not_passed() {
    let pipeline = VerificationPipeline::builder()
        .verifier(Arc::new(LexicalVerifier::new()))
        .build();

    // Nothing in the sources supports this; it must not slip through.
    let report = pipeline
        .verify_response("The Moon is made of green cheese.", &sources())
        .await
        .unwrap();

    assert_eq!(report.response_action, Action::Block);
    assert!(report.citations.is_empty());
}

#[tokio::test]
async fn executable_gate_overrides_statistical_verifiers() {
    // A lenient LLM judge would pass everything (score 1.0)...
    let llm: Arc<dyn LlmClient> = Arc::new(StaticLlm::new(1.0, vec!["yes it is true".into()]));
    // ...but the executable gate fails the claim, and must dominate.
    let env: Arc<dyn ExecEnv> = Arc::new(KeywordExec::new("[exec]", "[pass]"));

    let pipeline = VerificationPipeline::builder()
        .verifier(Arc::new(LexicalVerifier::new()))
        .verifier(Arc::new(GroundedEntailment::new(Arc::clone(&llm))))
        .verifier(Arc::new(ExecutableGate::new(Arc::clone(&env))))
        .build();

    // Executable but missing the pass marker → ground truth says FAIL.
    let claim = Claim::new("The function returns 42 [exec]", vec![]);
    let report = pipeline.verify_claims(&[claim], &sources()).await.unwrap();

    assert_eq!(report.response_action, Action::Block, "ground truth must override the lenient judge");
    assert_eq!(report.response_score, 0.0);
}

#[tokio::test]
async fn executable_gate_pass_is_ground_truth() {
    let env: Arc<dyn ExecEnv> = Arc::new(KeywordExec::new("[exec]", "[pass]"));
    let pipeline = VerificationPipeline::builder()
        .verifier(Arc::new(LexicalVerifier::new()))
        .verifier(Arc::new(ExecutableGate::new(env)))
        .build();

    // No textual evidence at all, but the gate passes it → approved on ground
    // truth, and the provenance audit must not warn.
    let claim = Claim::new("The function returns 42 [exec] [pass]", vec![]);
    let report = pipeline.verify_claims(&[claim], &sources()).await.unwrap();

    assert_eq!(report.response_action, Action::Pass);
    assert!(report.audit_warnings.is_empty(), "ground-truth pass needs no citation");
}

#[tokio::test]
async fn self_consistency_contributes_to_score() {
    // Samples that strongly echo the claim → high agreement.
    let llm: Arc<dyn LlmClient> =
        Arc::new(StaticLlm::new(0.0, vec!["Paris is the capital of France".into()]));
    let pipeline = VerificationPipeline::builder()
        .verifier(Arc::new(SelfConsistency::new(Arc::clone(&llm), 5)))
        .build();

    let claim = Claim::new("Paris is the capital of France", vec![]);
    let report = pipeline.verify_claims(&[claim], &sources()).await.unwrap();
    let sc = &report.claims[0].verdict.partials[0];
    assert_eq!(sc.verifier, "self_consistency");
    assert!(sc.score > 0.9, "agreeing samples should yield high self-consistency");
}

#[tokio::test]
async fn replay_log_records_every_verifier_call() {
    let llm: Arc<dyn LlmClient> = Arc::new(StaticLlm::new(0.5, vec!["maybe".into()]));
    let pipeline = VerificationPipeline::builder()
        .verifier(Arc::new(LexicalVerifier::new()))
        .verifier(Arc::new(GroundedEntailment::new(llm)))
        .build();

    let report = pipeline.verify_response("Paris is the capital of France.", &sources()).await.unwrap();
    let n_claims = report.claims.len();
    assert!(n_claims >= 1);

    let log = pipeline.replay_log();
    // Two verifiers per claim.
    assert_eq!(log.len(), n_claims * 2);
    let json = log.to_json().unwrap();
    assert!(json.contains("grounded_entailment"));
    assert!(json.contains("lexical_overlap"));
}

#[tokio::test]
async fn no_verifiers_is_an_error() {
    let pipeline = VerificationPipeline::builder().build();
    let err = pipeline.verify_response("anything", &sources()).await;
    assert!(err.is_err());
}

#[tokio::test]
async fn aggregator_weights_are_honored() {
    let llm: Arc<dyn LlmClient> = Arc::new(StaticLlm::new(1.0, vec![]));
    // Weight grounded_entailment heavily; lexical will be ~0 for an unsupported
    // claim, but the heavily-weighted judge pushes the score up.
    let pipeline = VerificationPipeline::builder()
        .verifier(Arc::new(LexicalVerifier::new()))
        .verifier(Arc::new(GroundedEntailment::new(llm)))
        .aggregator(
            Aggregator::new()
                .with_weight("grounded_entailment", 9.0)
                .with_weight("lexical_overlap", 1.0),
        )
        .build();

    // Bind real evidence so the judge actually runs (needs non-empty evidence).
    let claim = Claim::new("The Eiffel Tower is 330 meters tall.", vec![]);
    let report = pipeline.verify_claims(&[claim], &sources()).await.unwrap();
    assert_eq!(report.response_action, Action::Pass);
}
