//! Deterministic proof-search primitives ported from `proof_engine.py`.
//!
//! This engine only checks direct premises and one-step transitivity in the
//! declared relational fragment. It is not a theorem prover and never
//! substitutes for Lean kernel verification.

use crate::ucalculus::Claim;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofStep {
    pub rule: String,
    pub conclusion: String,
    pub from_premises: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofSearchResult {
    pub outcome: String,
    pub claim: String,
    pub steps: Vec<ProofStep>,
    pub remaining_obligations: Vec<String>,
    pub explanation: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    pub left: String,
    pub operator: String,
    pub right: String,
}

/// Port of Python's `_relation` regex for the ordered/equality fragment.
pub fn relation(text: &str) -> Option<Relation> {
    let bytes = text.as_bytes();
    for index in 1..bytes.len().saturating_sub(1) {
        let operator = if bytes[index..].starts_with(b">=") {
            Some((">=", 2))
        } else if bytes[index..].starts_with(b"<=") {
            Some(("<=", 2))
        } else if bytes[index] == b'=' {
            Some(("=", 1))
        } else if bytes[index] == b'>' {
            Some((">", 1))
        } else if bytes[index] == b'<' {
            Some(("<", 1))
        } else {
            None
        };
        if index > 0 && matches!(bytes[index - 1], b'<' | b'>') {
            continue;
        }
        if let Some((operator, width)) = operator {
            let left = text[..index].trim();
            let right = text[index + width..].trim();
            if !left.is_empty() && !right.is_empty() {
                return Some(Relation {
                    left: left.to_string(),
                    operator: operator.to_string(),
                    right: right.to_string(),
                });
            }
        }
    }
    None
}

/// Port of `proof_engine.search`; it returns evidence only for supported rules.
pub fn search(claim: &Claim) -> ProofSearchResult {
    let Some(target) = relation(&claim.conclusion) else {
        return ProofSearchResult {
            outcome: "under-specified".into(),
            claim: claim.conclusion.clone(),
            steps: Vec::new(),
            remaining_obligations: Vec::new(),
            explanation:
                "The proof search engine currently supports ordered and equality relations.".into(),
        };
    };

    let facts: Vec<Option<Relation>> = claim
        .premises
        .iter()
        .map(|premise| relation(&premise.text))
        .collect();

    for (premise, fact) in claim.premises.iter().zip(facts.iter()) {
        if fact.as_ref() == Some(&target) {
            return ProofSearchResult {
                outcome: "proved".into(),
                claim: claim.conclusion.clone(),
                steps: vec![ProofStep {
                    rule: "direct".into(),
                    conclusion: claim.conclusion.clone(),
                    from_premises: vec![premise.text.clone()],
                }],
                remaining_obligations: Vec::new(),
                explanation: "The conclusion is directly declared as a premise.".into(),
            };
        }
    }

    if target.operator == ">=" || target.operator == ">" {
        let edges: Vec<(&str, &str, &str)> = claim
            .premises
            .iter()
            .zip(facts.iter())
            .filter_map(|(premise, fact)| {
                let fact = fact.as_ref()?;
                if fact.operator == ">=" || fact.operator == ">" {
                    Some((
                        fact.left.as_str(),
                        fact.right.as_str(),
                        premise.text.as_str(),
                    ))
                } else {
                    None
                }
            })
            .collect();

        for (a, b, premise_one) in &edges {
            for (b_two, c, premise_two) in &edges {
                if b == b_two && *a == target.left.as_str() && *c == target.right.as_str() {
                    return ProofSearchResult {
                        outcome: "proved".into(),
                        claim: claim.conclusion.clone(),
                        steps: vec![ProofStep {
                            rule: "transitivity".into(),
                            conclusion: claim.conclusion.clone(),
                            from_premises: vec![
                                (*premise_one).to_string(),
                                (*premise_two).to_string(),
                            ],
                        }],
                        remaining_obligations: Vec::new(),
                        explanation:
                            "The conclusion follows by transitivity of the declared order.".into(),
                    };
                }
            }
        }
    }

    ProofSearchResult {
        outcome: "open".into(),
        claim: claim.conclusion.clone(),
        steps: Vec::new(),
        remaining_obligations: vec![claim.conclusion.clone()],
        explanation: "No supported proof rule closed the conclusion from the declared premises."
            .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ucalculus::{parse, Premise};

    fn claim(premises: &[&str], conclusion: &str) -> Claim {
        Claim {
            name: "Test".into(),
            premises: premises
                .iter()
                .map(|text| Premise {
                    text: (*text).into(),
                    normalized: (*text).into(),
                })
                .collect(),
            conclusion: conclusion.into(),
            source: None,
            status: "open".into(),
            tags: Vec::new(),
        }
    }

    #[test]
    fn relation_parser_matches_ordered_fragment() {
        let parsed = relation("drive u >= dissipation gamma").unwrap();
        assert_eq!(parsed.left, "drive u");
        assert_eq!(parsed.operator, ">=");
        assert_eq!(parsed.right, "dissipation gamma");
        assert!(relation("not a relation").is_none());
        assert!(relation(">= right").is_none());
        assert!(relation("left >=").is_none());
    }

    #[test]
    fn direct_premise_closes_goal() {
        let result = search(&claim(&["x >= y"], "x >= y"));
        assert_eq!(result.outcome, "proved");
        assert_eq!(result.steps[0].rule, "direct");
        assert_eq!(result.steps[0].from_premises, vec!["x >= y"]);
    }

    #[test]
    fn transitivity_closes_ordered_goal() {
        let result = search(&claim(&["a >= b", "b >= c"], "a >= c"));
        assert_eq!(result.outcome, "proved");
        assert_eq!(result.steps[0].rule, "transitivity");
        assert_eq!(result.steps[0].from_premises, vec!["a >= b", "b >= c"]);
    }

    #[test]
    fn unsupported_relation_is_under_specified() {
        let result = search(&claim(&["P"], "P implies Q"));
        assert_eq!(result.outcome, "under-specified");
        assert!(result.steps.is_empty());
    }

    #[test]
    fn unsupported_or_unclosed_claim_remains_open() {
        let result = search(&claim(&["a >= b"], "a >= c"));
        assert_eq!(result.outcome, "open");
        assert_eq!(result.remaining_obligations, vec!["a >= c"]);
    }

    #[test]
    fn parses_claim_through_native_universal_calculus() {
        let parsed = parse("claim A:\n given x >= y\n infer x >= y\n").unwrap();
        assert_eq!(search(&parsed).outcome, "proved");
    }
}
