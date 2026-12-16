//! Stable C ABI for the Archon Kernel native shared library.
//!
//! The JSON boundary keeps the ABI independent of Rust struct layout. The
//! caller owns both buffers; no allocation crosses the FFI boundary.

use crate::bft::{decide, BFTPeer, BFTVote};
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::slice;

const MAX_REQUEST_BYTES: usize = 1_048_576;
const MAX_OUTPUT_BYTES: usize = 4_194_304;

fn required_string(
    object: &serde_json::Map<String, Value>,
    key: &str,
) -> Result<String, String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("field '{key}' must be a string"))
}

fn optional_i64(
    object: &serde_json::Map<String, Value>,
    key: &str,
    default: i64,
) -> Result<i64, String> {
    match object.get(key) {
        None => Ok(default),
        Some(value) => value
            .as_i64()
            .ok_or_else(|| format!("field '{key}' must be an integer")),
    }
}

fn optional_bool(
    object: &serde_json::Map<String, Value>,
    key: &str,
    default: bool,
) -> Result<bool, String> {
    match object.get(key) {
        None => Ok(default),
        Some(value) => value
            .as_bool()
            .ok_or_else(|| format!("field '{key}' must be a boolean")),
    }
}

fn process_bft_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;

    let peer_values = object
        .get("peers")
        .and_then(Value::as_array)
        .ok_or_else(|| "field 'peers' must be an array".to_string())?;
    let vote_values = object
        .get("votes")
        .and_then(Value::as_array)
        .ok_or_else(|| "field 'votes' must be an array".to_string())?;

    let mut peers = Vec::with_capacity(peer_values.len());
    for (index, value) in peer_values.iter().enumerate() {
        let peer = value
            .as_object()
            .ok_or_else(|| format!("peers[{index}] must be an object"))?;
        peers.push(BFTPeer {
            node_id: required_string(peer, "node_id")?,
            weight: optional_i64(peer, "weight", 1)?,
            reputation: optional_i64(peer, "reputation", 100)?,
            faulty: optional_bool(peer, "faulty", false)?,
        });
    }

    let mut votes = Vec::with_capacity(vote_values.len());
    for (index, value) in vote_values.iter().enumerate() {
        let vote = value
            .as_object()
            .ok_or_else(|| format!("votes[{index}] must be an object"))?;
        votes.push(BFTVote {
            node_id: required_string(vote, "node_id")?,
            proposal_hash: required_string(vote, "proposal_hash")?,
            status: required_string(vote, "status")?,
            round: optional_i64(vote, "round", 0)?,
            nonce: match vote.get("nonce") {
                None => String::new(),
                Some(value) => value
                    .as_str()
                    .ok_or_else(|| format!("votes[{index}].nonce must be a string"))?
                    .to_owned(),
            },
        });
    }

    let fault_tolerance = optional_i64(object, "fault_tolerance", 1)?;
    let threshold = match object.get("threshold") {
        None => 2.0 / 3.0,
        Some(value) => value
            .as_f64()
            .ok_or_else(|| "field 'threshold' must be numeric".to_string())?,
    };

    let decision = decide(&peers, &votes, fault_tolerance, threshold);
    let result = json!({
        "proposal_hash": decision.proposal_hash,
        "status": decision.status,
        "accepted": decision.accepted,
        "quorum_weight": decision.quorum_weight,
        "total_weight": decision.total_weight,
        "required_weight": decision.required_weight,
        "fault_tolerance": decision.fault_tolerance,
        "minimum_nodes": decision.minimum_nodes,
        "equivocations": decision.equivocations,
        "votes": decision.votes.iter().map(|vote| json!({
            "node_id": vote.node_id,
            "proposal_hash": vote.proposal_hash,
            "status": vote.status,
            "round": vote.round,
            "nonce": vote.nonce,
        })).collect::<Vec<_>>(),
        "incentives": decision.incentives.iter().map(|incentive| json!({
            "node_id": incentive.node_id,
            "delta": incentive.delta,
            "reason": incentive.reason,
        })).collect::<Vec<_>>(),
        "explanation": decision.explanation,
    });
    serde_json::to_vec(&result).map_err(|error| format!("could not serialize BFT result: {error}"))
}

fn error_payload(message: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({"error": message}))
        .unwrap_or_else(|_| b"{\"error\":\"native failure\"}".to_vec())
}

/// ABI version. Increment only for incompatible C interface changes.
#[no_mangle]
pub extern "C" fn archon_kernel_abi_version() -> u32 {
    1
}

/// Run the native BFT decision engine using a JSON request/response boundary.
///
/// Request JSON:
/// `{"peers":[{"node_id":"n0","weight":1}],"votes":[{"node_id":"n0","proposal_hash":"p","status":"proven"}],"fault_tolerance":1,"threshold":0.6666666667}`.
///
/// Returns the response byte length. A negative return indicates an invalid
/// buffer argument or that the output buffer is too small (the required size
/// is returned negated). JSON-level errors are returned as `{"error":"..."}`.
///
/// # Safety
/// `input` must reference `input_len` readable bytes and `output` must
/// reference `output_capacity` writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_bft_decide_json(
    input: *const u8,
    input_len: usize,
    output: *mut u8,
    output_capacity: usize,
) -> isize {
    if input.is_null() || input_len == 0 {
        return -1;
    }
    if input_len > MAX_REQUEST_BYTES {
        return -2;
    }
    if output.is_null() || output_capacity == 0 {
        return -3;
    }

    let result = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: pointer validity and length are the caller's documented ABI contract.
        let bytes = unsafe { slice::from_raw_parts(input, input_len) };
        process_bft_request(bytes)
    }));

    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("BFT response exceeds the native ABI output bound"),
        Ok(Err(error)) => error_payload(&error),
        Err(_) => error_payload("panic contained at the native ABI boundary"),
    };

    if payload.len() > output_capacity {
        return -(payload.len() as isize);
    }

    // SAFETY: pointer validity and capacity are the caller's documented ABI contract.
    unsafe { ptr::copy_nonoverlapping(payload.as_ptr(), output, payload.len()) };
    payload.len() as isize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bft_json_boundary_preserves_python_golden_vector() {
        let mut peers = Vec::new();
        let mut votes = Vec::new();
        for index in 0..4 {
            let id = format!("n{index}");
            peers.push(json!({"node_id": id, "weight": 1, "reputation": 100, "faulty": false}));
            votes.push(json!({"node_id": id, "proposal_hash": "p", "status": "proven", "round": 0, "nonce": ""}));
        }
        let request = json!({"peers": peers, "votes": votes});
        let bytes = process_bft_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            response["proposal_hash"],
            "7dd7aa715f08d4751f67f18d546835edbc34babbc5322810d329a0a2fbabe8da"
        );
        assert!(response["accepted"].as_bool().unwrap());
        assert_eq!(response["status"], "proven");
        assert_eq!(response["quorum_weight"], 4);
    }

    #[test]
    fn malformed_bft_request_is_rejected_as_json_error() {
        let error =
            process_bft_request(br#"{"peers": "not-an-array", "votes": []}"#).unwrap_err();
        assert!(error.contains("peers"));
    }
}
