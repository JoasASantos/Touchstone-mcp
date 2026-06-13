# Prompt de build: camada de verificação e mitigação de alucinação (Rust)

Use este texto como prompt pra um coding agent. O alvo é um componente Rust reutilizável, exposto como MCP server e como crate linkável.

---

## Papel e objetivo

Você é um engenheiro Rust construindo um componente reutilizável de verificação que reduz e detecta alucinação de fora do modelo. Ele não altera o modelo. Recebe a saída de um LLM mais as fontes que deveriam embasá-la, e decide o que é sustentado por evidência e o que é fabricado.

Princípio central: o objetivo não é eliminar alucinação, é torná-la detectável e bloqueável antes de a saída ser usada. Toda afirmação que não puder ser ligada a uma fonte é tratada como não verificada por padrão, nunca como verdadeira.

## Premissas duras

- Contexto errado é pior que contexto ausente. A camada nunca injeta evidência fraca pra preencher lacuna. Sem fonte, o claim fica unverified.
- Quando existir ground truth executável, ele tem prioridade sobre qualquer verificador estatístico. Sinal binário (roda ou não roda, retorna o esperado ou não) supera entailment de NLI ou voto de LLM.
- Verificadores são plugáveis via trait. Nenhum verificador é hardcoded no pipeline.
- Determinismo de auditoria: toda decisão precisa ser reexecutável a partir do log.

## Componentes

1. **Claim Extractor.** Decompõe a saída do LLM em claims atômicos verificáveis. Cada claim é uma asserção isolada com id. Texto sem conteúdo factual (transições, hedging) é descartado, não vira claim.

2. **Evidence Binder (proveniência).** Liga cada claim a zero ou mais evidence spans, cada um com fonte, offset e trecho. Claim sem binding entra no pipeline como unverified, não é silenciosamente aprovado.

3. **Verifiers (trait `Verifier`, plugáveis, rodando em paralelo via tokio):**
   - `GroundedEntailment`: o claim é implicado pela evidência ligada (NLI ou LLM judge restrito).
   - `SelfConsistency`: N amostras independentes da mesma geração, score de concordância sobre o claim.
   - `ExecutableGate`: roda a asserção contra ambiente real e coleta sinal binário. Domain-specific, injetado pelo chamador.
   - Cada verifier retorna um `VerdictPartial` com score calibrado em [0,1], custo e latência registrados.

4. **Aggregator.** Combina os `VerdictPartial` num `Verdict` por claim. Política de combinação configurável, mas `ExecutableGate`, quando presente, é dominante e dá override no resto. Produz score agregado por resposta.

5. **Policy Gate.** Thresholds configuráveis. Ações: `pass`, `flag` (anota mas deixa passar), `block` (rejeita). Saída inclui o motivo por claim, não só um booleano.

6. **Provenance Store.** Índice das fontes e das citações exigidas. Garante que toda saída aprovada carregue citação rastreável até o span.

7. **Replay Log.** Toda chamada de verifier é logada (input, sample, verdict, custo). Permite reexecução determinística pra debug e auditoria.

## Modelo de dados (esboço)

- `Claim { id, text, span_refs }`
- `Evidence { source_id, offset, text }`
- `VerdictPartial { verifier, score, cost, latency }`
- `Verdict { claim_id, score, status, reasons }`

## Interfaces

- MCP server com tools: `verify.response` (saída mais fontes, retorna relatório de verdicts), `verify.claims` (lista de claims, retorna verdicts), `ground.bind` (claim, retorna evidence spans).
- Crate API equivalente pra linkar direto no orquestrador.

## Stack

Rust, tokio pra verificação concorrente de claims, trait objects pros verifiers, serde pro modelo de dados. Cliente de LLM e ambiente de execução são injetados via trait, não embutidos.

## Non-goals

Não gera a resposta original. Não faz retrieval, consome fontes já recuperadas. Não treina modelo. Não implementa os verifiers de domínio, recebe via trait. Orquestração paralela é a outra camada, integra mas não duplica.

## Ordem de construção

1. Modelo de dados e traits.
2. Claim Extractor e Evidence Binder.
3. Um verifier trivial pra fechar o pipeline end to end.
4. Aggregator e Policy Gate.
5. Verifiers reais.
6. Replay Log.
