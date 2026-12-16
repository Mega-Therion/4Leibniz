//! Native Universal Calculus parser and typed IR compiler ported from `ucalculus.py`.
//!
//! The emitted Lean source is deliberately an unverified proof obligation.
//! This module does not claim that a generated `sorry` skeleton is a proof;
//! Lean kernel verification remains the responsibility of the Python
//! Calculemus orchestration pipeline.

use crate::jsoncanon::sha256_hex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const STATUSES: [&str; 5] = ["open", "conjectured", "axiomatic", "derived", "proven"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Premise {
    pub text: String,
    pub normalized: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub name: String,
    pub premises: Vec<Premise>,
    pub conclusion: String,
    pub source: Option<String>,
    pub status: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArgumentIr {
    pub language: String,
    pub version: String,
    pub claim: Claim,
    pub fingerprint: String,
    pub proof_obligations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxError(pub String);

impl std::fmt::Display for SyntaxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SyntaxError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledClaim {
    pub ir: ArgumentIr,
    pub lean: String,
}

fn normalize(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn write_default_json(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => out.push_str(&value.to_string()),
        Value::String(value) => {
            out.push_str(&serde_json::to_string(value).expect("serializing a string cannot fail"));
        }
        Value::Array(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                write_default_json(value, out);
            }
            out.push(']');
        }
        Value::Object(values) => {
            let sorted: BTreeMap<&str, &Value> = values
                .iter()
                .map(|(key, value)| (key.as_str(), value))
                .collect();
            out.push('{');
            for (index, (key, value)) in sorted.iter().enumerate() {
                if index > 0 {
                    out.push_str(", ");
                }
                out.push_str(
                    &serde_json::to_string(key).expect("serializing a string key cannot fail"),
                );
                out.push_str(": ");
                write_default_json(value, out);
            }
            out.push('}');
        }
    }
}

fn python_default_json(value: &Value) -> String {
    let mut out = String::new();
    write_default_json(value, &mut out);
    out
}

/// Parse the line-oriented Universal Calculus claim language.
pub fn parse(text: &str) -> Result<Claim, SyntaxError> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let Some(first) = lines.first() else {
        return Err(SyntaxError(
            "expected `claim Name:` as the first declaration".into(),
        ));
    };
    if !first.starts_with("claim ") || !first.ends_with(':') {
        return Err(SyntaxError(
            "expected `claim Name:` as the first declaration".into(),
        ));
    }

    let name = first[6..first.len() - 1].trim();
    if !valid_name(name) {
        return Err(SyntaxError(format!("invalid claim name: {name}")));
    }

    let mut premises = Vec::new();
    let mut conclusion: Option<String> = None;
    let mut source = None;
    let mut status = "open".to_string();
    let mut tags = Vec::new();

    for line in lines.iter().skip(1) {
        if let Some(body) = line.strip_prefix("given ") {
            let body = normalize(body);
            if body.is_empty() {
                return Err(SyntaxError("a given clause cannot be empty".into()));
            }
            premises.push(Premise {
                normalized: normalize(&body.replace(">=", " ≥ ").replace("->", " → ")),
                text: body,
            });
        } else if let Some(body) = line.strip_prefix("infer ") {
            if conclusion.is_some() {
                return Err(SyntaxError("a claim may have only one infer clause".into()));
            }
            conclusion = Some(normalize(body));
        } else if let Some(body) = line.strip_prefix("source:") {
            source = Some(body.trim().to_string());
        } else if let Some(body) = line.strip_prefix("status:") {
            let candidate = body.trim().to_lowercase();
            if !STATUSES.contains(&candidate.as_str()) {
                return Err(SyntaxError(format!(
                    "unknown status {candidate:?}; expected one of {:?}",
                    STATUSES
                )));
            }
            status = candidate;
        } else if let Some(body) = line.strip_prefix("tag:") {
            tags.extend(
                body.split(',')
                    .map(str::trim)
                    .filter(|tag| !tag.is_empty())
                    .map(str::to_string),
            );
        } else {
            return Err(SyntaxError(format!("unrecognized clause: {line}")));
        }
    }

    let Some(conclusion) = conclusion else {
        return Err(SyntaxError("missing `infer ...` conclusion".into()));
    };

    Ok(Claim {
        name: name.to_string(),
        premises,
        conclusion,
        source,
        status,
        tags,
    })
}

/// Compile a claim into the same typed JSON IR and SHA-256 fingerprint as Python.
pub fn compile_claim(claim: Claim) -> Result<ArgumentIr, SyntaxError> {
    let value = serde_json::to_value(&claim)
        .map_err(|error| SyntaxError(format!("claim serialization failed: {error}")))?;
    let fingerprint = sha256_hex(&python_default_json(&value));
    let mut proof_obligations: Vec<String> = claim
        .premises
        .iter()
        .map(|premise| premise.text.clone())
        .collect();
    proof_obligations.push(claim.conclusion.clone());

    Ok(ArgumentIr {
        language: "Leibniz Universal Calculus".into(),
        version: "0.1".into(),
        claim,
        fingerprint,
        proof_obligations,
    })
}

/// Emit the reference compiler's explicitly unverified Lean proof-obligation skeleton.
pub fn emit_lean(ir: &ArgumentIr) -> String {
    let claim = &ir.claim;
    let assumptions = claim
        .premises
        .iter()
        .enumerate()
        .map(|(index, premise)| format!("  (h{} : {})", index + 1, premise.text))
        .collect::<Vec<_>>()
        .join("\n");
    let source = claim
        .source
        .as_deref()
        .filter(|source| !source.is_empty())
        .map(|source| format!("\nSource: {source}"))
        .unwrap_or_default();
    format!(
        "/-- Generated from Universal Calculus IR {}. UNVERIFIED PROOF OBLIGATION.{} -/\n/- Verification status: unverified; this file is not proof evidence. -/\ntheorem {}{} : {} := by\n  sorry\n",
        ir.fingerprint,
        source,
        claim.name,
        if assumptions.is_empty() {
            String::new()
        } else {
            format!(" {assumptions}")
        },
        claim.conclusion
    )
}

pub fn compile_text(text: &str) -> Result<CompiledClaim, SyntaxError> {
    let claim = parse(text)?;
    let ir = compile_claim(claim)?;
    let lean = emit_lean(&ir);
    Ok(CompiledClaim { ir, lean })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "claim Stability:\n  given drive u >= dissipation gamma\n  given gamma >= continuity_floor\n  infer u >= continuity_floor\n  source: Harmonia Praestabilita\n  tag: physics, logic\n";

    #[test]
    fn parser_and_fingerprint_match_python_reference() {
        let compiled = compile_text(SAMPLE).unwrap();
        assert_eq!(compiled.ir.claim.name, "Stability");
        assert_eq!(compiled.ir.claim.premises.len(), 2);
        assert_eq!(
            compiled.ir.claim.premises[0].normalized,
            "drive u ≥ dissipation gamma"
        );
        assert_eq!(
            compiled.ir.fingerprint,
            "8f00a2c422155698336baaa8d8be71e7464c7eec5f3bdece9a1544ceb02c2d38"
        );
        assert_eq!(
            compiled.ir.proof_obligations,
            vec![
                "drive u >= dissipation gamma",
                "gamma >= continuity_floor",
                "u >= continuity_floor"
            ]
        );
    }

    #[test]
    fn translated_operators_do_not_leave_duplicate_whitespace() {
        let claim = parse(
            r#"claim A:
 given x >= y
 infer x >= y
"#,
        )
        .unwrap();
        assert_eq!(claim.premises[0].normalized, "x ≥ y");
    }

    #[test]
    fn parser_preserves_default_status_and_accumulates_tags() {
        let claim = parse("claim A:\n  infer x = x\n  tag: one, two\n  tag: three\n").unwrap();
        assert_eq!(claim.status, "open");
        assert_eq!(claim.tags, vec!["one", "two", "three"]);
        assert_eq!(claim.source, None);
    }

    #[test]
    fn parser_rejects_bad_declarations_and_statuses() {
        assert!(parse("").unwrap_err().0.contains("expected"));
        assert!(parse("claim 2bad:\n infer x\n")
            .unwrap_err()
            .0
            .contains("invalid claim name"));
        assert!(parse("claim A:\n given   \n infer x\n")
            .unwrap_err()
            .0
            .contains("unrecognized clause"));
        assert!(parse("claim A:\n infer x\n infer y\n")
            .unwrap_err()
            .0
            .contains("only one infer"));
        assert!(parse("claim A:\n infer x\n status: magic\n")
            .unwrap_err()
            .0
            .contains("unknown status"));
        assert!(parse("claim A:\n infer x\n unknown: y\n")
            .unwrap_err()
            .0
            .contains("unrecognized clause"));
        assert!(parse("claim A:\n given x\n")
            .unwrap_err()
            .0
            .contains("missing"));
    }

    #[test]
    fn emitted_lean_remains_explicitly_unverified() {
        let compiled = compile_text(SAMPLE).unwrap();
        assert!(compiled.lean.contains("UNVERIFIED PROOF OBLIGATION"));
        assert!(compiled.lean.contains("sorry"));
        assert!(compiled.lean.contains("Verification status: unverified"));
    }
}
