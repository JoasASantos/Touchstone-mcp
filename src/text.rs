//! Deterministic text utilities shared by the extractor, binder and the
//! lexical verifier. Kept dependency-free so behaviour is fully reproducible.

use std::collections::BTreeSet;

/// Split text into sentences, returning each sentence with its starting char
/// offset in the original string. Splits on `.`, `!`, `?` followed by space or
/// end of input. Deterministic and offset-preserving.
pub fn sentences(text: &str) -> Vec<(usize, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        let is_terminal = matches!(c, '.' | '!' | '?');
        let at_end = i + 1 >= chars.len();
        let next_is_break = at_end || chars[i + 1].is_whitespace();
        if is_terminal && next_is_break {
            let raw: String = chars[start..=i].iter().collect();
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                // Recover the offset of the trimmed sentence within the slice.
                let lead_ws = raw.chars().take_while(|c| c.is_whitespace()).count();
                out.push((start + lead_ws, trimmed.to_string()));
            }
            i += 1;
            while i < chars.len() && chars[i].is_whitespace() {
                i += 1;
            }
            start = i;
            continue;
        }
        i += 1;
    }
    if start < chars.len() {
        let raw: String = chars[start..].iter().collect();
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let lead_ws = raw.chars().take_while(|c| c.is_whitespace()).count();
            out.push((start + lead_ws, trimmed.to_string()));
        }
    }
    out
}

/// Lowercased alphanumeric tokens, with very common stopwords removed so that
/// lexical overlap reflects content rather than function words.
pub fn tokens(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_lowercase())
        .filter(|t| !is_stopword(t))
        .collect()
}

/// Jaccard similarity over content-token sets, in `[0, 1]`.
pub fn jaccard(a: &BTreeSet<String>, b: &BTreeSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = a.union(b).count() as f64;
    inter / union
}

/// Fraction of `claim` tokens that also appear in `evidence` tokens — an
/// asymmetric "is the claim covered by the evidence" measure.
pub fn coverage(claim: &BTreeSet<String>, evidence: &BTreeSet<String>) -> f64 {
    if claim.is_empty() {
        return 0.0;
    }
    let covered = claim.iter().filter(|t| evidence.contains(*t)).count() as f64;
    covered / claim.len() as f64
}

fn is_stopword(t: &str) -> bool {
    const STOP: &[&str] = &[
        "the", "a", "an", "is", "are", "was", "were", "be", "been", "to", "of",
        "and", "or", "in", "on", "at", "for", "with", "that", "this", "it",
        "as", "by", "from", "but", "not", "no", "so", "if", "then", "than",
    ];
    STOP.contains(&t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_and_keeps_offsets() {
        let s = "Alpha is one. Beta is two! Gamma?";
        let parts = sentences(s);
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].1, "Alpha is one.");
        // Offsets point at the start of each sentence.
        assert_eq!(&s[parts[1].0..parts[1].0 + 4], "Beta");
    }

    #[test]
    fn coverage_is_asymmetric() {
        let claim = tokens("paris is the capital of france");
        let ev = tokens("the capital of france is paris, a large city");
        assert!(coverage(&claim, &ev) > 0.99);
    }
}
