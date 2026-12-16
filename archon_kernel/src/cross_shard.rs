//! Native implementation of the Phase 10 cross-shard transaction model.
//!
//! This is a faithful port of cross_shard.py's in-memory two-phase prepare /
//! commit coordinator and snapshot recovery. It is not a distributed consensus
//! protocol and does not make independent shard writes crash-atomic.

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

const ZERO_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

fn escape_json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if ('\u{20}'..='\u{7E}').contains(&c) => out.push(c),
            c if (c as u32) <= 0xFFFF => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => {
                let value = (c as u32) - 0x1_0000;
                let high = 0xD800 + (value >> 10);
                let low = 0xDC00 + (value & 0x3FF);
                out.push_str(&format!("\\u{:04x}\\u{:04x}", high, low));
            }
        }
    }
    out.push('"');
    out
}

fn canonical_json(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => escape_json_string(value),
        Value::Array(values) => {
            let parts: Vec<String> = values.iter().map(canonical_json).collect();
            format!("[{}]", parts.join(","))
        }
        Value::Object(object) => {
            let mut entries: Vec<_> = object.iter().collect();
            entries.sort_by(|left, right| left.0.cmp(right.0));
            let parts: Vec<String> = entries
                .into_iter()
                .map(|(key, value)| {
                    format!("{}:{}", escape_json_string(key), canonical_json(value))
                })
                .collect();
            format!("{{{}}}", parts.join(","))
        }
    }
}

fn digest(value: &Value) -> String {
    let hash = Sha256::digest(canonical_json(value).as_bytes());
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Debug, Clone)]
struct Shard {
    shard_id: String,
    state: Map<String, Value>,
    prepared: Map<String, Value>,
    log_entries: Vec<Value>,
}

impl Shard {
    fn from_json(value: &Value, index: usize) -> Result<Self, String> {
        let object = value
            .as_object()
            .ok_or_else(|| format!("shards[{index}] must be an object"))?;
        let shard_id = object
            .get("shard_id")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("shards[{index}].shard_id must be a string"))?
            .to_string();
        let state = match object.get("state") {
            None => Map::new(),
            Some(value) => value
                .as_object()
                .cloned()
                .ok_or_else(|| format!("shards[{index}].state must be an object"))?,
        };
        let prepared = match object.get("prepared") {
            None => Map::new(),
            Some(value) => value
                .as_object()
                .cloned()
                .ok_or_else(|| format!("shards[{index}].prepared must be an object"))?,
        };
        let log_entries = match object.get("log_entries") {
            None => Vec::new(),
            Some(value) => value
                .as_array()
                .cloned()
                .ok_or_else(|| format!("shards[{index}].log_entries must be an array"))?,
        };

        // Rebuild and validate the append-only chain before accepting caller state.
        let mut expected_previous = ZERO_HASH.to_string();
        for (entry_index, entry) in log_entries.iter().enumerate() {
            let entry_object = entry.as_object().ok_or_else(|| {
                format!("shards[{index}].log_entries[{entry_index}] must be an object")
            })?;
            let sequence = entry_object
                .get("sequence")
                .and_then(Value::as_u64)
                .ok_or_else(|| "log entry sequence must be a non-negative integer".to_string())?;
            if sequence != (entry_index + 1) as u64 {
                return Err("non-contiguous log".to_string());
            }
            let proposal_id = entry_object
                .get("proposal_id")
                .and_then(Value::as_str)
                .ok_or_else(|| "log entry proposal_id must be a string".to_string())?;
            let payload = entry_object
                .get("payload")
                .ok_or_else(|| "log entry payload is required".to_string())?;
            let previous_hash = entry_object
                .get("previous_hash")
                .and_then(Value::as_str)
                .ok_or_else(|| "log entry previous_hash must be a string".to_string())?;
            let entry_hash = entry_object
                .get("entry_hash")
                .and_then(Value::as_str)
                .ok_or_else(|| "log entry entry_hash must be a string".to_string())?;
            if previous_hash != expected_previous {
                return Err("corrupt log entry previous_hash".to_string());
            }
            let body = json!({
                "sequence": sequence,
                "proposal_id": proposal_id,
                "payload": payload,
                "previous_hash": previous_hash,
            });
            let calculated = digest(&body);
            if entry_hash != calculated {
                return Err("corrupt log entry hash".to_string());
            }
            expected_previous = entry_hash.to_string();
        }

        Ok(Self {
            shard_id,
            state,
            prepared,
            log_entries,
        })
    }

    fn prepare(&mut self, txid: &str, writes: &Map<String, Value>) -> bool {
        if let Some(existing) = self.prepared.get(txid) {
            return existing.get("digest").and_then(Value::as_str)
                == Some(digest(&Value::Object(writes.clone())).as_str());
        }
        if writes
            .iter()
            .any(|(key, value)| !self.state.contains_key(key) && value.is_null())
        {
            return false;
        }
        self.prepared.insert(
            txid.to_string(),
            json!({
                "writes": writes,
                "digest": digest(&Value::Object(writes.clone())),
                "phase": "prepared",
            }),
        );
        true
    }

    fn commit(&mut self, txid: &str) -> bool {
        let Some(item) = self.prepared.get(txid).cloned() else {
            return false;
        };
        let Some(writes) = item.get("writes").and_then(Value::as_object).cloned() else {
            return false;
        };
        for (key, value) in &writes {
            self.state.insert(key.clone(), value.clone());
        }
        self.append_log(txid, json!({"writes": writes, "phase": "commit"}));
        if let Some(prepared) = self.prepared.get_mut(txid).and_then(Value::as_object_mut) {
            prepared.insert("phase".to_string(), Value::String("committed".to_string()));
        }
        true
    }

    fn abort(&mut self, txid: &str) -> bool {
        if let Some(prepared) = self.prepared.get_mut(txid).and_then(Value::as_object_mut) {
            prepared.insert("phase".to_string(), Value::String("aborted".to_string()));
        }
        true
    }

    fn append_log(&mut self, proposal_id: &str, payload: Value) {
        let sequence = self.log_entries.len() as u64 + 1;
        let previous_hash = self
            .log_entries
            .last()
            .and_then(|entry| entry.get("entry_hash"))
            .and_then(Value::as_str)
            .unwrap_or(ZERO_HASH);
        let body = json!({
            "sequence": sequence,
            "proposal_id": proposal_id,
            "payload": payload,
            "previous_hash": previous_hash,
        });
        let entry = json!({
            "sequence": sequence,
            "proposal_id": proposal_id,
            "payload": payload,
            "previous_hash": previous_hash,
            "entry_hash": digest(&body),
        });
        self.log_entries.push(entry);
    }

    fn snapshot(&self) -> Value {
        let head_hash = self
            .log_entries
            .last()
            .and_then(|entry| entry.get("entry_hash"))
            .and_then(Value::as_str)
            .unwrap_or(ZERO_HASH);
        json!({
            "shard_id": self.shard_id,
            "state": self.state,
            "log": {
                "last_sequence": self.log_entries.len(),
                "head_hash": head_hash,
                "entries": self.log_entries,
            },
            "state_hash": digest(&Value::Object(self.state.clone())),
            "prepared": self.prepared,
        })
    }
}

fn load_shards(value: &Value) -> Result<Vec<Shard>, String> {
    let values = value
        .as_array()
        .ok_or_else(|| "field 'shards' must be an array".to_string())?;
    let mut shards = Vec::with_capacity(values.len());
    let mut seen = HashSet::new();
    for (index, value) in values.iter().enumerate() {
        let shard = Shard::from_json(value, index)?;
        if !seen.insert(shard.shard_id.clone()) {
            return Err(format!("duplicate shard_id '{}'", shard.shard_id));
        }
        shards.push(shard);
    }
    Ok(shards)
}

fn output_shards(shards: &[Shard]) -> Value {
    Value::Array(
        shards
            .iter()
            .map(|shard| {
                let mut snapshot = shard.snapshot();
                if let Some(object) = snapshot.as_object_mut() {
                    object.insert(
                        "prepared".to_string(),
                        Value::Object(shard.prepared.clone()),
                    );
                }
                snapshot
            })
            .collect(),
    )
}

pub fn atomic_commit_json(request: &Value) -> Result<Value, String> {
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let txid = object
        .get("txid")
        .and_then(Value::as_str)
        .ok_or_else(|| "field 'txid' must be a string".to_string())?;
    let mut shards = load_shards(
        object
            .get("shards")
            .ok_or_else(|| "field 'shards' is required".to_string())?,
    )?;
    let writes_by_shard = object
        .get("writes_by_shard")
        .and_then(Value::as_object)
        .ok_or_else(|| "field 'writes_by_shard' must be an object".to_string())?;

    let ids: Vec<String> = shards.iter().map(|shard| shard.shard_id.clone()).collect();
    let reachable: HashSet<String> = match object.get("reachable") {
        None => ids.iter().cloned().collect(),
        Some(value) => {
            let values = value
                .as_array()
                .ok_or_else(|| "field 'reachable' must be an array".to_string())?;
            let mut reachable = HashSet::new();
            for item in values {
                let id = item
                    .as_str()
                    .ok_or_else(|| "reachable entries must be strings".to_string())?;
                reachable.insert(id.to_string());
            }
            reachable
        }
    };

    let mut prepared = Vec::new();
    for shard_index in 0..shards.len() {
        let shard_id = shards[shard_index].shard_id.clone();
        let writes = match writes_by_shard.get(&shard_id) {
            None => Map::new(),
            Some(value) => value
                .as_object()
                .cloned()
                .ok_or_else(|| format!("writes for shard '{shard_id}' must be an object"))?,
        };
        if !reachable.contains(&shard_id) || !shards[shard_index].prepare(txid, &writes) {
            for prepared_id in &prepared {
                if let Some(shard) = shards.iter_mut().find(|s| &s.shard_id == prepared_id) {
                    shard.abort(txid);
                }
            }
            let receipt_body = json!({
                "txid": txid,
                "phase": "aborted",
                "prepared": prepared,
            });
            let receipt = json!({
                "txid": txid,
                "phase": "aborted",
                "participants": ids,
                "prepared": prepared,
                "committed": [],
                "aborted": prepared,
                "reason": "partition or prepare failure",
                "receipt": digest(&receipt_body),
            });
            return Ok(json!({"receipt": receipt, "shards": output_shards(&shards)}));
        }
        prepared.push(shard_id);
    }

    let mut committed = Vec::new();
    for shard_index in 0..shards.len() {
        let shard_id = shards[shard_index].shard_id.clone();
        if !reachable.contains(&shard_id) {
            let receipt_body = json!({
                "txid": txid,
                "phase": "in_doubt",
                "prepared": prepared,
            });
            let receipt = json!({
                "txid": txid,
                "phase": "in_doubt",
                "participants": ids,
                "prepared": prepared,
                "committed": committed,
                "aborted": [],
                "reason": "partition during commit",
                "receipt": digest(&receipt_body),
            });
            return Ok(json!({"receipt": receipt, "shards": output_shards(&shards)}));
        }
        shards[shard_index].commit(txid);
        committed.push(shard_id);
    }

    let receipt_body = json!({
        "txid": txid,
        "phase": "committed",
        "committed": committed,
    });
    let receipt = json!({
        "txid": txid,
        "phase": "committed",
        "participants": ids,
        "prepared": prepared,
        "committed": committed,
        "aborted": [],
        "reason": "",
        "receipt": digest(&receipt_body),
    });
    Ok(json!({"receipt": receipt, "shards": output_shards(&shards)}))
}

pub fn recover_in_doubt_json(request: &Value) -> Result<Value, String> {
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let txid = object
        .get("txid")
        .and_then(Value::as_str)
        .ok_or_else(|| "field 'txid' must be a string".to_string())?;
    let decision = object
        .get("decision")
        .and_then(Value::as_str)
        .ok_or_else(|| "field 'decision' must be a string".to_string())?;
    if decision != "commit" && decision != "abort" {
        return Err("invalid coordinator decision".to_string());
    }
    let mut shards = load_shards(
        object
            .get("shards")
            .ok_or_else(|| "field 'shards' is required".to_string())?,
    )?;

    let mut resolved = Vec::new();
    for shard in &mut shards {
        if shard.prepared.contains_key(txid) {
            if decision == "commit" {
                shard.commit(txid);
            } else {
                shard.abort(txid);
            }
            resolved.push(shard.shard_id.clone());
        }
    }

    let receipt_body = json!({
        "txid": txid,
        "decision": decision,
        "resolved": resolved,
    });
    Ok(json!({
        "txid": txid,
        "decision": decision,
        "resolved_shards": resolved,
        "receipt": digest(&receipt_body),
        "shards": output_shards(&shards),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shard(id: &str, initial: Value) -> Value {
        json!({
            "shard_id": id,
            "state": initial,
            "prepared": {},
            "log_entries": [],
        })
    }

    #[test]
    fn atomic_commit_matches_reference_receipt_and_mutates_each_shard() {
        let request = json!({
            "txid": "tx-1",
            "shards": [
                shard("a", json!({"balance": 10})),
                shard("b", json!({"balance": 20}))
            ],
            "writes_by_shard": {
                "a": {"balance": 7},
                "b": {"balance": 23}
            }
        });
        let result = atomic_commit_json(&request).unwrap();
        assert_eq!(result["receipt"]["phase"], "committed");
        assert_eq!(result["receipt"]["participants"], json!(["a", "b"]));
        assert_eq!(result["shards"][0]["state"]["balance"], 7);
        assert_eq!(result["shards"][1]["state"]["balance"], 23);
        assert_eq!(result["shards"][0]["log"]["last_sequence"], 1);
        assert_eq!(
            result["receipt"]["receipt"],
            "6e96ea24ece851ec6957c4e6730d4bdb4b5233385e1e49b18ceb6e417d267f7d"
        );
    }

    #[test]
    fn failed_prepare_aborts_previously_prepared_shards() {
        let request = json!({
            "txid": "tx-2",
            "shards": [
                shard("a", json!({"balance": 10})),
                shard("b", json!({}))
            ],
            "writes_by_shard": {
                "a": {"balance": 7},
                "b": {"new_key": null}
            }
        });
        let result = atomic_commit_json(&request).unwrap();
        assert_eq!(result["receipt"]["phase"], "aborted");
        assert_eq!(result["shards"][0]["prepared"]["tx-2"]["phase"], "aborted");
        assert_eq!(result["shards"][0]["state"]["balance"], 10);
    }

    #[test]
    fn recover_commits_prepared_transaction_and_appends_log() {
        let request = json!({
            "txid": "tx-3",
            "decision": "commit",
            "shards": [{
                "shard_id": "a",
                "state": {"balance": 10},
                "prepared": {
                    "tx-3": {
                        "writes": {"balance": 9},
                        "digest": "prepared-digest",
                        "phase": "prepared"
                    }
                },
                "log_entries": []
            }]
        });
        let result = recover_in_doubt_json(&request).unwrap();
        assert_eq!(result["decision"], "commit");
        assert_eq!(result["shards"][0]["state"]["balance"], 9);
        assert_eq!(result["shards"][0]["log"]["last_sequence"], 1);
    }

    #[test]
    fn rejects_corrupt_or_noncontiguous_log_before_mutation() {
        let request = json!({
            "txid": "tx-4",
            "shards": [{
                "shard_id": "a",
                "state": {},
                "prepared": {},
                "log_entries": [{
                    "sequence": 2,
                    "proposal_id": "prior",
                    "payload": {},
                    "previous_hash": "0",
                    "entry_hash": "bad"
                }]
            }],
            "writes_by_shard": {}
        });
        assert_eq!(
            atomic_commit_json(&request).unwrap_err(),
            "non-contiguous log"
        );
    }
}
