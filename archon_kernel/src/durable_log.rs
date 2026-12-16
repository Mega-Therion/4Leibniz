//! Durable ordered consensus log ported from `durable_log.py`.
//!
//! Preserves the Python reference's monotone sequence, hash chain, canonical
//! JSON digest, and recovery checks. This is a local append-only model, not a
//! replicated consensus protocol or a claim of durable disk persistence.

use crate::jsoncanon::{escape_json_string, sha256_hex};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    pub sequence: u64,
    pub proposal_id: String,
    pub payload: Value,
    pub previous_hash: String,
    pub entry_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogSnapshot {
    pub last_sequence: u64,
    pub head_hash: String,
    pub entries: Vec<LogEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogError {
    SequenceGapOrReplay,
    NonContiguousLog,
    CorruptLogEntry,
}

impl std::fmt::Display for LogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SequenceGapOrReplay => write!(f, "sequence gap or replay"),
            Self::NonContiguousLog => write!(f, "non-contiguous log"),
            Self::CorruptLogEntry => write!(f, "corrupt log entry"),
        }
    }
}

impl std::error::Error for LogError {}

fn write_python_json(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
        Value::Number(value) => out.push_str(&value.to_string()),
        Value::String(value) => out.push_str(&escape_json_string(value)),
        Value::Array(values) => {
            out.push('[');
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                write_python_json(value, out);
            }
            out.push(']');
        }
        Value::Object(values) => {
            let sorted: BTreeMap<&str, &Value> =
                values.iter().map(|(key, value)| (key.as_str(), value)).collect();
            out.push('{');
            for (index, (key, value)) in sorted.iter().enumerate() {
                if index > 0 {
                    out.push(',');
                }
                out.push_str(&escape_json_string(key));
                out.push(':');
                write_python_json(value, out);
            }
            out.push('}');
        }
    }
}

/// Serialize JSON with the same sorted keys, compact separators, and ASCII
/// escaping used by Python's `json.dumps(value, sort_keys=True, separators=(',', ':'))`.
pub fn canonical_json(value: &Value) -> String {
    let mut out = String::new();
    write_python_json(value, &mut out);
    out
}

/// SHA-256 of the Python-compatible canonical JSON representation.
pub fn digest_value(value: &Value) -> String {
    sha256_hex(&canonical_json(value))
}

fn entry_digest(
    sequence: u64,
    proposal_id: &str,
    payload: &Value,
    previous_hash: &str,
) -> String {
    let body = serde_json::json!({
        "sequence": sequence,
        "proposal_id": proposal_id,
        "payload": payload,
        "previous_hash": previous_hash,
    });
    digest_value(&body)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OrderedLog {
    entries: Vec<LogEntry>,
}

impl OrderedLog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_entries(entries: Vec<LogEntry>) -> Result<Self, LogError> {
        let mut log = Self::new();
        log.recover(entries)?;
        Ok(log)
    }

    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    pub fn head(&self) -> Option<&LogEntry> {
        self.entries.last()
    }

    pub fn append(
        &mut self,
        proposal_id: impl Into<String>,
        payload: Value,
        sequence: Option<u64>,
    ) -> Result<LogEntry, LogError> {
        let expected = self.entries.len() as u64 + 1;
        if sequence.is_some_and(|sequence| sequence != expected) {
            return Err(LogError::SequenceGapOrReplay);
        }
        let previous_hash = self
            .head()
            .map(|entry| entry.entry_hash.clone())
            .unwrap_or_else(|| "0".repeat(64));
        let proposal_id = proposal_id.into();
        let entry = LogEntry {
            sequence: expected,
            entry_hash: entry_digest(expected, &proposal_id, &payload, &previous_hash),
            proposal_id,
            payload,
            previous_hash,
        };
        self.entries.push(entry.clone());
        Ok(entry)
    }

    pub fn recover(&mut self, entries: Vec<LogEntry>) -> Result<(), LogError> {
        self.entries.clear();
        for entry in entries {
            let expected = self.entries.len() as u64 + 1;
            if entry.sequence != expected {
                self.entries.clear();
                return Err(LogError::NonContiguousLog);
            }
            let expected_previous = self
                .head()
                .map(|prior| prior.entry_hash.clone())
                .unwrap_or_else(|| "0".repeat(64));
            if entry.previous_hash != expected_previous
                || entry.entry_hash
                    != entry_digest(
                        entry.sequence,
                        &entry.proposal_id,
                        &entry.payload,
                        &entry.previous_hash,
                    )
            {
                self.entries.clear();
                return Err(LogError::CorruptLogEntry);
            }
            self.entries.push(entry);
        }
        Ok(())
    }

    pub fn snapshot(&self) -> LogSnapshot {
        LogSnapshot {
            last_sequence: self.entries.len() as u64,
            head_hash: self
                .head()
                .map(|entry| entry.entry_hash.clone())
                .unwrap_or_else(|| "0".repeat(64)),
            entries: self.entries.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_and_recovery_match_python_golden_hashes() {
        let mut log = OrderedLog::new();
        let first = log
            .append(
                "tx-1",
                serde_json::json!({"writes":{"balance":10,"memo":"café"},"phase":"commit"}),
                None,
            )
            .unwrap();
        assert_eq!(
            first.entry_hash,
            "cde6ecb30822b8ee27de293f89c2ff3ab7d888bf9610f52635baaba207afea36"
        );
        let second = log
            .append(
                "tx-2",
                serde_json::json!({"phase":"commit","writes":{"balance":20}}),
                None,
            )
            .unwrap();
        assert_eq!(
            second.entry_hash,
            "33cbd57c67735dd46302fc2431824408eecbc71973559ca01faa240901775d4f"
        );
        let recovered = OrderedLog::from_entries(log.entries().to_vec()).unwrap();
        assert_eq!(recovered, log);
        assert_eq!(recovered.snapshot().last_sequence, 2);
    }

    #[test]
    fn rejects_sequence_gaps_and_replays() {
        let mut log = OrderedLog::new();
        assert_eq!(
            log.append("p", serde_json::json!({}), Some(2)),
            Err(LogError::SequenceGapOrReplay)
        );
        log.append("p", serde_json::json!({}), None).unwrap();
        assert_eq!(
            log.append("p2", serde_json::json!({}), Some(1)),
            Err(LogError::SequenceGapOrReplay)
        );
    }

    #[test]
    fn rejects_tampered_payload_and_non_contiguous_recovery() {
        let mut log = OrderedLog::new();
        log.append("p", serde_json::json!({"x": 1}), None).unwrap();
        let mut tampered = log.entries().to_vec();
        tampered[0].payload = serde_json::json!({"x": 2});
        assert_eq!(
            OrderedLog::from_entries(tampered),
            Err(LogError::CorruptLogEntry)
        );

        let mut gap = log.entries().to_vec();
        gap[0].sequence = 2;
        assert_eq!(
            OrderedLog::from_entries(gap),
            Err(LogError::NonContiguousLog)
        );
    }

    #[test]
    fn canonical_json_sorts_and_ascii_escapes() {
        let value = serde_json::json!({"z": "café", "a": [true, null, 1]});
        assert_eq!(
            canonical_json(&value),
            r#"{"a":[true,null,1],"z":"caf\u00e9"}"#
        );
    }
}
