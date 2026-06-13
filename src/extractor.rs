//! Default claim extractor.
//!
//! Heuristic and deterministic: it splits the output into sentences and keeps
//! only those that carry factual content, dropping pure transitions and
//! hedging. It does not call an LLM — extraction quality is traded for full
//! reproducibility. A smarter extractor can be swapped in via the
//! [`ClaimExtractor`] trait.

use crate::model::{Claim, SpanRef};
use crate::text::sentences;
use crate::traits::ClaimExtractor;

#[derive(Debug, Default, Clone)]
pub struct HeuristicExtractor;

impl HeuristicExtractor {
    pub fn new() -> Self {
        Self
    }

    /// A sentence is factual if it is not purely a transition/hedge and either
    /// contains a number, a capitalized word (likely an entity), or enough
    /// content words to assert something.
    fn is_factual(sentence: &str) -> bool {
        let lower = sentence.to_lowercase();
        let trimmed = lower.trim();

        // Pure hedging / transition openers with no real assertion.
        const NON_FACTUAL: &[&str] = &[
            "however", "in conclusion", "to summarize", "in summary",
            "let me think", "note that", "as mentioned", "on the other hand",
            "first", "second", "finally", "moreover", "furthermore", "overall",
        ];
        if NON_FACTUAL.iter().any(|p| trimmed == *p || trimmed.starts_with(&format!("{p},")) || trimmed.starts_with(&format!("{p} ")) && trimmed.split_whitespace().count() <= 2)
        {
            return false;
        }

        let words: Vec<&str> = sentence.split_whitespace().collect();
        if words.len() < 3 {
            return false;
        }
        let has_number = sentence.chars().any(|c| c.is_ascii_digit());
        // Capitalized word that is not the first word → candidate entity.
        let has_entity = words
            .iter()
            .skip(1)
            .any(|w| w.chars().next().map(|c| c.is_uppercase()).unwrap_or(false));
        has_number || has_entity || words.len() >= 4
    }
}

impl ClaimExtractor for HeuristicExtractor {
    fn extract(&self, output: &str) -> Vec<Claim> {
        sentences(output)
            .into_iter()
            .filter(|(_, s)| Self::is_factual(s))
            .map(|(offset, s)| {
                let len = s.chars().count();
                Claim::new(s, vec![SpanRef { start: offset, end: offset + len }])
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drops_transitions_keeps_facts() {
        let out = "However, this is interesting. The Eiffel Tower is 330 meters tall. Finally.";
        let claims = HeuristicExtractor::new().extract(out);
        assert_eq!(claims.len(), 1);
        assert!(claims[0].text.contains("Eiffel Tower"));
        assert!(!claims[0].span_refs.is_empty());
    }
}
