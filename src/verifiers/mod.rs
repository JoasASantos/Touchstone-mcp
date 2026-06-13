//! Pluggable verifiers. Each implements [`crate::traits::Verifier`] and is run
//! concurrently by the pipeline. None is hardcoded into the pipeline — callers
//! choose which to register.

mod executable_gate;
mod grounded_entailment;
mod lexical;
mod self_consistency;

pub use executable_gate::ExecutableGate;
pub use grounded_entailment::GroundedEntailment;
pub use lexical::LexicalVerifier;
pub use self_consistency::SelfConsistency;
