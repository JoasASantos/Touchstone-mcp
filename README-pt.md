# Touchstone

Uma **camada de verificação** reutilizável e agnóstica ao modelo, que torna a
alucinação de LLM *detectável e bloqueável* de fora do modelo. Recebe a saída de
um LLM mais as fontes que deveriam embasá-la e decide o que é sustentado por
evidência e o que é fabricado.

> Princípio central: um claim que não puder ser ligado a uma fonte é
> `Unverified` por padrão — nunca tratado silenciosamente como verdadeiro.
> Contexto errado é pior que contexto ausente, então a camada nunca injeta
> evidência fraca pra preencher lacuna.

Distribuída como **crate linkável** e como **MCP server**.

## Pipeline

```
saída ──▶ Claim Extractor ──▶ Evidence Binder ──▶ Verifiers (concorrentes) ──▶
          Aggregator ──▶ Policy Gate ──▶ Provenance ──▶ Relatório
                                                  └────▶ Replay Log
```

| Etapa | Tipo | Responsabilidade |
|-------|------|------------------|
| `extractor` | `HeuristicExtractor` (plugável via `ClaimExtractor`) | decompõe a saída em claims atômicos, descarta hedging/transições |
| `binder` | `LexicalBinder` (plugável via `EvidenceBinder`) | liga claims a evidence spans com proveniência; não liga nada em vez de fabricar |
| `verifiers` | trait objects `Verifier`, em paralelo via tokio | `LexicalVerifier`, `GroundedEntailment`, `SelfConsistency`, `ExecutableGate` |
| `aggregator` | `Aggregator` | combina os partials; **ground truth executável domina** os sinais estatísticos |
| `policy` | `PolicyGate` | thresholds → `pass` / `flag` / `block`, com motivo por claim |
| `provenance` | `ProvenanceStore` | todo claim aprovado carrega citação rastreável |
| `replay` | `ReplayLog` | toda chamada de verifier logada para auditoria determinística |

## Premissas duras codificadas

- **Contexto ausente é melhor que contexto errado** — sem evidência ⇒ `Unverified`, o binder nunca preenche lacunas.
- **Ground truth executável vence** — um partial do `ExecutableGate` é `dominant` e dá override em votos de NLI/LLM no aggregator.
- **Tudo é plugável** — nenhum verifier, cliente de LLM ou ambiente de execução é hardcoded; todos injetados via trait.
- **Auditoria determinística** — ids por content-hash (sem rand/uuid), partials ordenados antes de agregar, replay log completo.

## Uso como crate

```rust
use std::sync::Arc;
use touchstone::{VerificationPipeline, model::Source};
use touchstone::verifiers::LexicalVerifier;

let pipeline = VerificationPipeline::builder()
    .verifier(Arc::new(LexicalVerifier::new()))
    // .verifier(Arc::new(GroundedEntailment::new(meu_llm)))  // injete seu LLM
    // .verifier(Arc::new(ExecutableGate::new(meu_env)))      // injete ground truth
    .build();

let sources = vec![Source { id: "wiki".into(), text: "Paris is the capital of France.".into() }];
let report = pipeline.verify_response("Paris is the capital of France.", &sources).await?;
assert_eq!(report.response_action, touchstone::Action::Pass);
```

## MCP server

```
cargo run --bin touchstone-mcp
```

JSON-RPC 2.0 delimitado por newline sobre stdio. Tools:

- `verify.response` — `{ output, sources }` → relatório completo de verdicts
- `verify.claims` — `{ claims, sources }` → verdicts para os claims dados
- `ground.bind` — `{ claim, sources }` → evidence spans ligados

O server padrão usa o `LexicalVerifier` (sem dependências externas). Para os
verifiers estatísticos ou executáveis, linke o crate e injete seu próprio
`LlmClient` / `ExecEnv`.

## Build e testes

```
cargo build          # lib + binário touchstone-mcp
cargo test           # 9 unit + 8 integração + doctest
cargo clippy --all-targets
```

---

🇬🇧 English version: [README.md](README.md)
