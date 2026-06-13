# Touchstone

🇧🇷 Versão em português: [README-pt.md](README-pt.md)

A reusable, model-agnostic **verification layer** that makes LLM hallucination
*detectable and blockable* from outside the model. It takes an LLM's output plus
the sources that should ground it and decides what is supported by evidence and
what is fabricated.

> Core principle: a claim that cannot be tied to a source is `Unverified` by
> default — never silently treated as true. Wrong context is worse than missing
> context, so the layer never injects weak evidence to fill a gap.

It ships as both a **linkable crate** and an **MCP server**.

## Pipeline

```
output ──▶ Claim Extractor ──▶ Evidence Binder ──▶ Verifiers (concurrent) ──▶
           Aggregator ──▶ Policy Gate ──▶ Provenance ──▶ Report
                                                  └────▶ Replay Log
```

| Stage | Type | Responsibility |
|-------|------|----------------|
| `extractor` | `HeuristicExtractor` (pluggable via `ClaimExtractor`) | split output into atomic claims, drop hedging/transitions |
| `binder` | `LexicalBinder` (pluggable via `EvidenceBinder`) | link claims to evidence spans with provenance; bind nothing rather than fabricate |
| `verifiers` | `Verifier` trait objects, run in parallel via tokio | `LexicalVerifier`, `GroundedEntailment`, `SelfConsistency`, `ExecutableGate` |
| `aggregator` | `Aggregator` | combine partials; **executable ground truth dominates** statistical signals |
| `policy` | `PolicyGate` | thresholds → `pass` / `flag` / `block`, with per-claim reasons |
| `provenance` | `ProvenanceStore` | every approved claim carries a traceable citation |
| `replay` | `ReplayLog` | every verifier call logged for deterministic audit |

## Hard premises encoded

- **Missing context beats wrong context** — no evidence ⇒ `Unverified`, the binder never pads gaps.
- **Executable ground truth wins** — an `ExecutableGate` partial is `dominant` and overrides NLI/LLM votes in the aggregator.
- **Everything is pluggable** — no verifier, LLM client, or execution env is hardcoded; all injected via traits.
- **Deterministic audit** — content-hash ids (no rand/uuid), partials sorted before aggregation, full replay log.

## Crate usage

```rust
use std::sync::Arc;
use touchstone::{VerificationPipeline, model::Source};
use touchstone::verifiers::LexicalVerifier;

let pipeline = VerificationPipeline::builder()
    .verifier(Arc::new(LexicalVerifier::new()))
    // .verifier(Arc::new(GroundedEntailment::new(my_llm)))   // inject your LLM
    // .verifier(Arc::new(ExecutableGate::new(my_env)))       // inject ground truth
    .build();

let sources = vec![Source { id: "wiki".into(), text: "Paris is the capital of France.".into() }];
let report = pipeline.verify_response("Paris is the capital of France.", &sources).await?;
assert_eq!(report.response_action, touchstone::Action::Pass);
```

## MCP server

```
cargo run --bin touchstone-mcp
```

Newline-delimited JSON-RPC 2.0 over stdio. Tools:

- `verify.response` — `{ output, sources }` → full verdict report
- `verify.claims` — `{ claims, sources }` → verdicts for given claims
- `ground.bind` — `{ claim, sources }` → bound evidence spans

The default server wires up the dependency-free `LexicalVerifier`. To use the
statistical or executable verifiers, link the crate and inject your own
`LlmClient` / `ExecEnv`.

## Build & test

```
cargo build          # lib + touchstone-mcp binary
cargo test           # 9 unit + 8 integration + doctest
cargo clippy --all-targets
```
