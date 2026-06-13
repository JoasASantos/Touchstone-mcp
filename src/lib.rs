//! # Touchstone
//!
//! A reusable, model-agnostic verification layer that makes LLM hallucination
//! *detectable and blockable* from the outside. It does not change the model:
//! it takes a model's output plus the sources that should ground it and decides
//! what is supported by evidence and what is fabricated.
//!
//! Core principle: any claim that cannot be tied to a source is treated as
//! `Unverified` by default — never as true. Wrong context is worse than missing
//! context, so the layer never injects weak evidence to fill a gap.
//!
//! ## Pipeline
//!
//! 1. [`extractor`] decomposes the output into atomic [`model::Claim`]s.
//! 2. [`binder`] links each claim to [`model::Evidence`] spans (provenance).
//! 3. [`verifiers`] (pluggable, run concurrently) each emit a
//!    [`model::VerdictPartial`].
//! 4. [`aggregator`] combines them into a [`model::Verdict`]; an executable
//!    ground-truth signal dominates statistical ones.
//! 5. [`policy`] applies thresholds → `pass` / `flag` / `block`.
//! 6. [`provenance`] guarantees approved claims carry traceable citations.
//! 7. [`replay`] logs every verifier call for deterministic audit.
//!
//! ```no_run
//! use std::sync::Arc;
//! use touchstone::{VerificationPipeline, model::Source};
//! use touchstone::verifiers::LexicalVerifier;
//!
//! # async fn run() -> touchstone::error::Result<()> {
//! let pipeline = VerificationPipeline::builder()
//!     .verifier(Arc::new(LexicalVerifier::new()))
//!     .build();
//!
//! let sources = vec![Source { id: "wiki".into(), text: "Paris is the capital of France.".into() }];
//! let report = pipeline.verify_response("Paris is the capital of France.", &sources).await?;
//! println!("{:?}", report.response_action);
//! # Ok(()) }
//! ```

pub mod aggregator;
pub mod binder;
pub mod error;
pub mod extractor;
pub mod model;
pub mod pipeline;
pub mod policy;
pub mod provenance;
pub mod replay;
pub mod report;
pub mod testing;
pub mod text;
pub mod traits;
pub mod verifiers;

pub use pipeline::{PipelineBuilder, VerificationPipeline};
pub use policy::{Action, PolicyGate};
pub use report::{ClaimReport, ResponseReport};
