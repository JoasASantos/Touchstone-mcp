//! Default evidence binder.
//!
//! For each claim it scans the supplied sources sentence-by-sentence and binds
//! the spans whose lexical overlap with the claim clears a threshold. If
//! nothing clears the bar it binds nothing — the claim then flows through the
//! pipeline as `Unverified`. It never invents weak evidence to fill a gap
//! (`Contexto errado é pior que contexto ausente`).

use crate::model::{Claim, Evidence, Source};
use crate::text::{jaccard, sentences, tokens};
use crate::traits::EvidenceBinder;

#[derive(Debug, Clone)]
pub struct LexicalBinder {
    /// Minimum Jaccard overlap for a source sentence to count as evidence.
    pub threshold: f64,
    /// Maximum number of spans bound per claim.
    pub max_spans: usize,
}

impl Default for LexicalBinder {
    fn default() -> Self {
        Self { threshold: 0.18, max_spans: 3 }
    }
}

impl LexicalBinder {
    pub fn new(threshold: f64, max_spans: usize) -> Self {
        Self { threshold, max_spans }
    }
}

impl EvidenceBinder for LexicalBinder {
    fn bind(&self, claim: &Claim, sources: &[Source]) -> Vec<Evidence> {
        let claim_tokens = tokens(&claim.text);
        let mut scored: Vec<(f64, Evidence)> = Vec::new();

        for source in sources {
            for (offset, sentence) in sentences(&source.text) {
                let sim = jaccard(&claim_tokens, &tokens(&sentence));
                if sim >= self.threshold {
                    scored.push((
                        sim,
                        Evidence {
                            source_id: source.id.clone(),
                            offset,
                            text: sentence,
                        },
                    ));
                }
            }
        }

        // Highest overlap first; deterministic tie-break by (source, offset).
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.source_id.cmp(&b.1.source_id))
                .then_with(|| a.1.offset.cmp(&b.1.offset))
        });
        scored.truncate(self.max_spans);
        scored.into_iter().map(|(_, e)| e).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binds_overlapping_source_and_skips_unrelated() {
        let claim = Claim::new("The Eiffel Tower is 330 meters tall", vec![]);
        let sources = vec![
            Source { id: "wiki".into(), text: "The Eiffel Tower stands 330 meters tall in Paris.".into() },
            Source { id: "noise".into(), text: "Bananas are a popular yellow fruit.".into() },
        ];
        let ev = LexicalBinder::default().bind(&claim, &sources);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].source_id, "wiki");
    }

    #[test]
    fn binds_nothing_when_no_overlap() {
        let claim = Claim::new("Quantum chromodynamics governs the strong force", vec![]);
        let sources = vec![Source { id: "s".into(), text: "Bananas are yellow.".into() }];
        assert!(LexicalBinder::default().bind(&claim, &sources).is_empty());
    }
}
