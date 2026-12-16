//! Stable C ABI for the Archon Kernel native shared library.
//!
//! The JSON boundary keeps the ABI independent of Rust struct layout. The
//! caller owns both buffers; no allocation crosses the FFI boundary.

use crate::bft::{decide, BFTPeer, BFTVote};
use crate::counterexample::{
    estimate_search_steps, find as find_counterexample, Claim as CounterexampleClaim,
    Premise as CounterexamplePremise,
};
use crate::durable_log::{LogEntry, OrderedLog};
use crate::multiprover::{aggregate, ProofReport};
use crate::zk_verify::{verify_groth16, SnarkJsVerifier};
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;
use std::slice;

const MAX_REQUEST_BYTES: usize = 1_048_576;
const MAX_OUTPUT_BYTES: usize = 4_194_304;

fn required_string(object: &serde_json::Map<String, Value>, key: &str) -> Result<String, String> {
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

fn report_value(report: &ProofReport) -> Value {
    json!({
        "prover_id": report.prover_id,
        "artifact_digest": report.artifact_digest,
        "status": report.status,
        "independent_kernel": report.independent_kernel,
        "signature_verified": report.signature_verified,
        "rationale": report.rationale,
    })
}

fn process_aggregate_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let report_values = object
        .get("reports")
        .and_then(Value::as_array)
        .ok_or_else(|| "field 'reports' must be an array".to_string())?;

    let mut reports = Vec::with_capacity(report_values.len());
    for (index, value) in report_values.iter().enumerate() {
        let report = value
            .as_object()
            .ok_or_else(|| format!("reports[{index}] must be an object"))?;
        reports.push(ProofReport {
            prover_id: required_string(report, "prover_id")?,
            artifact_digest: required_string(report, "artifact_digest")?,
            status: required_string(report, "status")?,
            independent_kernel: optional_bool(report, "independent_kernel", false)?,
            signature_verified: optional_bool(report, "signature_verified", false)?,
            rationale: match report.get("rationale") {
                None => String::new(),
                Some(value) => value
                    .as_str()
                    .ok_or_else(|| format!("reports[{index}].rationale must be a string"))?
                    .to_owned(),
            },
        });
    }

    let required = match object.get("required") {
        None => 2,
        Some(value) => value
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| "field 'required' must be a non-negative integer".to_string())?,
    };
    let require_independent = optional_bool(object, "require_independent", true)?;
    let result = aggregate(&reports, required, require_independent);

    let value = json!({
        "artifact_digest": result.artifact_digest,
        "accepted": result.accepted,
        "status": result.status,
        "report_count": result.report_count,
        "quorum_required": result.quorum_required,
        "matching_reports": result.matching_reports,
        "independent_kernel_reports": result.independent_kernel_reports,
        "signed_reports": result.signed_reports,
        "reports": result.reports.iter().map(report_value).collect::<Vec<_>>(),
        "dissent": result.dissent.iter().map(report_value).collect::<Vec<_>>(),
        "receipt": result.receipt,
        "explanation": result.explanation,
    });
    serde_json::to_vec(&value)
        .map_err(|error| format!("could not serialize multi-prover result: {error}"))
}

/// Execute native multi-prover evidence aggregation using the version-1 JSON ABI.
///
/// # Safety
/// `input` must reference `input_len` readable bytes and `output` must
/// reference `output_capacity` writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_multiprover_aggregate_json(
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
        process_aggregate_request(bytes)
    }));

    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("multi-prover response exceeds the native ABI output bound"),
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

fn process_groth16_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let proof = object
        .get("proof")
        .ok_or_else(|| "field 'proof' is required".to_string())?;
    let public_signals = object
        .get("public_signals")
        .and_then(Value::as_array)
        .ok_or_else(|| "field 'public_signals' must be an array".to_string())?;
    let verification_key = object
        .get("verification_key")
        .ok_or_else(|| "field 'verification_key' is required".to_string())?;
    let circuits_dir = required_string(object, "circuits_dir")?;

    let mut backend = SnarkJsVerifier::new(circuits_dir);
    if let Some(npx) = object.get("npx") {
        backend.npx = npx
            .as_str()
            .ok_or_else(|| "field 'npx' must be a string".to_string())?
            .to_owned();
    }

    let outcome = verify_groth16(proof, public_signals, Some(verification_key), &backend);
    let result = json!({
        "verified": outcome.verified,
        "status": outcome.status.as_str(),
        "reason": outcome.reason,
        "output": outcome.output,
    });
    serde_json::to_vec(&result)
        .map_err(|error| format!("could not serialize Groth16 result: {error}"))
}

/// Run the Rust Groth16 shape gate and snarkjs verification backend.
///
/// # Safety
/// `input` must reference `input_len` readable bytes and `output` must
/// reference `output_capacity` writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_groth16_verify_json(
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
        process_groth16_request(bytes)
    }));

    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("Groth16 response exceeds the native ABI output bound"),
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

fn process_cross_shard_atomic_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let result = crate::cross_shard::atomic_commit_json(&request)?;
    serde_json::to_vec(&result)
        .map_err(|error| format!("could not serialize cross-shard result: {error}"))
}

/// Run the native Phase 10 two-phase cross-shard coordinator.
///
/// # Safety
/// input must reference input_len readable bytes and output must reference
/// output_capacity writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_cross_shard_atomic_commit_json(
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
        process_cross_shard_atomic_request(bytes)
    }));
    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("cross-shard response exceeds the native ABI output bound"),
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

fn process_cross_shard_recovery_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let result = crate::cross_shard::recover_in_doubt_json(&request)?;
    serde_json::to_vec(&result)
        .map_err(|error| format!("could not serialize cross-shard recovery result: {error}"))
}

/// Resolve prepared shard transactions using a coordinator commit/abort decision.
///
/// # Safety
/// input must reference input_len readable bytes and output must reference
/// output_capacity writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_cross_shard_recover_json(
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
        process_cross_shard_recovery_request(bytes)
    }));
    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => {
            error_payload("cross-shard recovery response exceeds the native ABI output bound")
        }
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

fn process_consensus_request(input: &[u8]) -> Result<Vec<u8>, String> {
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
        let capabilities = match peer.get("capabilities") {
            None => vec!["lean".to_string(), "search".to_string()],
            Some(Value::Array(values)) => values
                .iter()
                .enumerate()
                .map(|(cap_index, value)| {
                    value.as_str().map(str::to_owned).ok_or_else(|| {
                        format!("peers[{index}].capabilities[{cap_index}] must be a string")
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => {
                return Err(format!("peers[{index}].capabilities must be an array"));
            }
        };
        peers.push(crate::consensus::Peer {
            node_id: required_string(peer, "node_id")?,
            weight: optional_i64(peer, "weight", 1)?,
            capabilities,
        });
    }

    let mut votes = Vec::with_capacity(vote_values.len());
    for (index, value) in vote_values.iter().enumerate() {
        let vote = value
            .as_object()
            .ok_or_else(|| format!("votes[{index}] must be an object"))?;
        let rationale = match vote.get("rationale") {
            None => String::new(),
            Some(value) => value
                .as_str()
                .ok_or_else(|| format!("votes[{index}].rationale must be a string"))?
                .to_owned(),
        };
        votes.push(crate::consensus::Vote {
            node_id: required_string(vote, "node_id")?,
            proposal_hash: required_string(vote, "proposal_hash")?,
            status: required_string(vote, "status")?,
            rationale,
        });
    }

    let threshold = match object.get("threshold") {
        None => 2.0 / 3.0,
        Some(value) => value
            .as_f64()
            .ok_or_else(|| "field 'threshold' must be numeric".to_string())?,
    };
    let result = crate::consensus::reach_consensus(&peers, &votes, threshold);
    serde_json::to_vec(&crate::consensus::result_json(&result))
        .map_err(|error| format!("could not serialize consensus result: {error}"))
}

/// Run the native weighted consensus primitive through the version-1 JSON ABI.
///
/// # Safety
/// input must reference input_len readable bytes and output must reference
/// output_capacity writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_consensus_reach_json(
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
        process_consensus_request(bytes)
    }));
    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("consensus response exceeds the native ABI output bound"),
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

fn process_ucalculus_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let text = required_string(object, "text")?;
    let compiled = crate::ucalculus::compile_text(&text).map_err(|error| error.to_string())?;
    let mut result = serde_json::to_value(&compiled.ir)
        .map_err(|error| format!("could not serialize Universal Calculus IR: {error}"))?;
    let object = result
        .as_object_mut()
        .ok_or_else(|| "Universal Calculus IR did not serialize to an object".to_string())?;
    object.insert("lean".into(), Value::String(compiled.lean));
    serde_json::to_vec(&result)
        .map_err(|error| format!("could not serialize Universal Calculus result: {error}"))
}

/// Compile a Universal Calculus claim to typed IR and an explicitly unverified
/// Lean obligation through the version-1 JSON ABI.
///
/// # Safety
/// input must reference input_len readable bytes and output must reference
/// output_capacity writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_ucalculus_compile_json(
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
        process_ucalculus_request(bytes)
    }));
    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => {
            error_payload("Universal Calculus response exceeds the native ABI output bound")
        }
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

fn process_proof_search_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let claim_value = object
        .get("claim")
        .cloned()
        .ok_or_else(|| "field 'claim' is required".to_string())?;
    let claim: crate::ucalculus::Claim =
        serde_json::from_value(claim_value).map_err(|error| format!("invalid claim: {error}"))?;
    let result = crate::proof_engine::search(&claim);
    serde_json::to_vec(&result)
        .map_err(|error| format!("could not serialize proof-search result: {error}"))
}

/// Run the bounded native relational proof-search engine through the JSON ABI.
/// This returns only direct-premise or transitivity evidence; it is not a Lean proof.
///
/// # Safety
/// `input` must reference `input_len` readable bytes and `output` must reference
/// `output_capacity` writable bytes for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn archon_proof_search_json(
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
        process_proof_search_request(bytes)
    }));
    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("proof-search response exceeds the native ABI output bound"),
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

fn process_durable_log_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let operation = required_string(object, "operation")?;

    let entry_values = match object.get("entries") {
        None => Vec::new(),
        Some(value) => value
            .as_array()
            .cloned()
            .ok_or_else(|| "field 'entries' must be an array".to_string())?,
    };
    let entries: Vec<LogEntry> = serde_json::from_value(Value::Array(entry_values))
        .map_err(|error| format!("invalid durable-log entries: {error}"))?;
    let mut log = OrderedLog::new();
    log.recover(entries)
        .map_err(|error| format!("durable-log recovery failed: {error}"))?;

    let response = match operation.as_str() {
        "snapshot" | "recover" => json!({
            "snapshot": log.snapshot(),
        }),
        "append" => {
            let proposal_id = required_string(object, "proposal_id")?;
            let payload = object
                .get("payload")
                .cloned()
                .ok_or_else(|| "field 'payload' is required".to_string())?;
            let sequence = match object.get("sequence") {
                None | Some(Value::Null) => None,
                Some(value) => Some(value.as_u64().ok_or_else(|| {
                    "field 'sequence' must be a non-negative integer".to_string()
                })?),
            };
            let entry = log
                .append(proposal_id, payload, sequence)
                .map_err(|error| error.to_string())?;
            json!({
                "entry": entry,
                "snapshot": log.snapshot(),
            })
        }
        _ => return Err(format!("unsupported durable-log operation: {operation}")),
    };
    serde_json::to_vec(&response)
        .map_err(|error| format!("could not serialize durable-log response: {error}"))
}

/// Native ordered hash-chain log. Persistence and replication remain host responsibilities.
///
/// # Safety
/// The input and output pointers must be valid for their declared lengths.
#[no_mangle]
pub unsafe extern "C" fn archon_durable_log_json(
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
        process_durable_log_request(bytes)
    }));
    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("durable-log response exceeds the native ABI output bound"),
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


const MAX_COUNTEREXAMPLE_SEARCH_STEPS: u64 = 1_000_000;

fn process_counterexample_request(input: &[u8]) -> Result<Vec<u8>, String> {
    let request: Value =
        serde_json::from_slice(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let object = request
        .as_object()
        .ok_or_else(|| "request must be a JSON object".to_string())?;
    let claim_value = object
        .get("claim")
        .and_then(Value::as_object)
        .ok_or_else(|| "field 'claim' must be a JSON object".to_string())?;

    let name = required_string(claim_value, "name")?;
    let conclusion = required_string(claim_value, "conclusion")?;
    let premise_values = claim_value
        .get("premises")
        .and_then(Value::as_array)
        .ok_or_else(|| "field 'claim.premises' must be an array".to_string())?;
    if premise_values.len() > 128 {
        return Err("counterexample claim has too many premises".to_string());
    }
    let mut premises = Vec::with_capacity(premise_values.len());
    for (index, value) in premise_values.iter().enumerate() {
        let premise = value
            .as_object()
            .ok_or_else(|| format!("claim.premises[{index}] must be an object"))?;
        let text = required_string(premise, "text")?;
        let normalized = premise
            .get("normalized")
            .and_then(Value::as_str)
            .unwrap_or(&text)
            .to_string();
        premises.push(CounterexamplePremise { text, normalized });
    }

    let source = match claim_value.get("source") {
        None | Some(Value::Null) => None,
        Some(value) => Some(
            value
                .as_str()
                .ok_or_else(|| "field 'claim.source' must be a string or null".to_string())?
                .to_string(),
        ),
    };
    let status = match claim_value.get("status") {
        None => "open".to_string(),
        Some(value) => value
            .as_str()
            .ok_or_else(|| "field 'claim.status' must be a string".to_string())?
            .to_string(),
    };
    let tags = match claim_value.get("tags") {
        None => Vec::new(),
        Some(value) => value
            .as_array()
            .ok_or_else(|| "field 'claim.tags' must be an array".to_string())?
            .iter()
            .enumerate()
            .map(|(index, tag)| {
                tag.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| format!("claim.tags[{index}] must be a string"))
            })
            .collect::<Result<Vec<_>, _>>()?,
    };

    let max_bound = match object.get("max_bound") {
        None => 3_i64,
        Some(value) => value
            .as_i64()
            .ok_or_else(|| "field 'max_bound' must be an integer".to_string())?,
    };
    let claim = CounterexampleClaim {
        name,
        premises,
        conclusion,
        source,
        status,
        tags,
    };
    let estimated_steps = estimate_search_steps(&claim, max_bound)
        .ok_or_else(|| "counterexample search workload overflow".to_string())?;
    if estimated_steps > MAX_COUNTEREXAMPLE_SEARCH_STEPS {
        return Err(format!(
            "native search work limit exceeded: {estimated_steps} assignments"
        ));
    }

    let result = find_counterexample(&claim, max_bound);
    let response = json!({
        "outcome": result.outcome,
        "model": result.model,
        "bound": result.bound,
        "assignment": result.assignment,
        "satisfied_premises": result.satisfied_premises,
        "violated_conclusion": result.violated_conclusion,
        "fingerprint": result.fingerprint,
        "explanation": result.explanation,
    });
    serde_json::to_vec(&response)
        .map_err(|error| format!("could not serialize counterexample result: {error}"))
}

/// Run bounded integer counterexample search. A no-witness result is inconclusive,
/// never a proof. Native search is capped at one million assignments per request.
///
/// # Safety
/// Input and output pointers must be valid for their declared lengths.
#[no_mangle]
pub unsafe extern "C" fn archon_counterexample_find_json(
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
        process_counterexample_request(bytes)
    }));
    let payload = match result {
        Ok(Ok(bytes)) if bytes.len() <= MAX_OUTPUT_BYTES => bytes,
        Ok(Ok(_)) => error_payload("counterexample response exceeds the native ABI output bound"),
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
    fn counterexample_json_boundary_preserves_python_golden_fingerprint() {
        let request = json!({
            "claim": {
                "name": "Test",
                "premises": [{"text": "x >= y", "normalized": "x ≥ y"}],
                "conclusion": "x > y",
                "source": null,
                "status": "open",
                "tags": []
            },
            "max_bound": 3
        });
        let bytes = process_counterexample_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["outcome"], "refuted");
        assert_eq!(response["model"], "integers");
        assert_eq!(response["bound"], 0);
        assert_eq!(response["assignment"]["x"], 0);
        assert_eq!(response["assignment"]["y"], 0);
        assert_eq!(
            response["fingerprint"],
            "87cf2473ebb40c8ce85a43321ef9100035aad16e8610628b6b60649b1f7a01e8"
        );
    }

    #[test]
    fn counterexample_json_boundary_rejects_work_above_native_budget() {
        let request = json!({
            "claim": {
                "name": "Test",
                "premises": [{"text": "x >= y", "normalized": "x ≥ y"}],
                "conclusion": "x > y",
                "source": null,
                "status": "open",
                "tags": []
            },
            "max_bound": 100
        });
        let error = process_counterexample_request(&serde_json::to_vec(&request).unwrap())
            .unwrap_err();
        assert!(error.contains("native search work limit exceeded"));
    }

    #[test]
    fn durable_log_json_boundary_preserves_python_golden_digest_and_recovery() {
        let request = json!({
            "operation": "append",
            "entries": [],
            "proposal_id": "tx-1",
            "payload": {
                "writes": {"balance": 10, "memo": "café"},
                "phase": "commit"
            }
        });
        let bytes = process_durable_log_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(
            response["entry"]["entry_hash"],
            "cde6ecb30822b8ee27de293f89c2ff3ab7d888bf9610f52635baaba207afea36"
        );
        assert_eq!(response["snapshot"]["last_sequence"], 1);

        let recover = json!({
            "operation": "recover",
            "entries": response["snapshot"]["entries"]
        });
        let recovered =
            process_durable_log_request(&serde_json::to_vec(&recover).unwrap()).unwrap();
        let recovered_value: Value = serde_json::from_slice(&recovered).unwrap();
        assert_eq!(recovered_value["snapshot"], response["snapshot"]);
    }

    #[test]
    fn durable_log_json_boundary_rejects_tampered_recovery() {
        let request = json!({
            "operation": "recover",
            "entries": [{
                "sequence": 1,
                "proposal_id": "tx-1",
                "payload": {"value": "tampered"},
                "previous_hash": "0000000000000000000000000000000000000000000000000000000000000000",
                "entry_hash": "0000000000000000000000000000000000000000000000000000000000000000"
            }]
        });
        let error =
            process_durable_log_request(&serde_json::to_vec(&request).unwrap()).unwrap_err();
        assert!(error.contains("durable-log recovery failed"));
    }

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
    fn multiprover_json_boundary_preserves_python_golden_receipt() {
        let reports = json!([
            {"prover_id": "a", "artifact_digest": "d", "status": "proven", "independent_kernel": true, "signature_verified": true, "rationale": ""},
            {"prover_id": "b", "artifact_digest": "d", "status": "proven", "independent_kernel": true, "signature_verified": true, "rationale": ""},
            {"prover_id": "c", "artifact_digest": "d", "status": "proven", "independent_kernel": false, "signature_verified": true, "rationale": ""}
        ]);
        let request = json!({"reports": reports});
        let bytes = process_aggregate_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(response["accepted"].as_bool().unwrap());
        assert_eq!(response["status"], "proven");
        assert_eq!(response["independent_kernel_reports"], 2);
        assert_eq!(
            response["receipt"],
            "3d3dcc432341bae68287f2c33e87ee261acc3a890e544a2a6e5162a7af7cb7a1"
        );
    }

    #[test]
    fn groth16_json_boundary_rejects_malformed_proof_without_running_backend() {
        let request = json!({
            "proof": {},
            "public_signals": [],
            "verification_key": {},
            "circuits_dir": ".",
        });
        let bytes = process_groth16_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["verified"], false);
        assert_eq!(response["status"], "malformed");
        assert!(response["reason"]
            .as_str()
            .unwrap()
            .contains("proof missing"));
    }

    #[test]
    fn consensus_json_boundary_preserves_weighted_vote_semantics() {
        let request = json!({
            "peers": [{"node_id": "a"}, {"node_id": "b"}, {"node_id": "c"}],
            "votes": [
                {"node_id": "a", "proposal_hash": "p", "status": "derived"},
                {"node_id": "b", "proposal_hash": "p", "status": "derived"},
                {"node_id": "c", "proposal_hash": "p", "status": "open"}
            ]
        });
        let bytes = process_consensus_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["status"], "derived");
        assert_eq!(response["accepted"], true);
        assert_eq!(response["quorum_weight"], 2);
        assert_eq!(response["dissent"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn ucalculus_json_boundary_returns_ir_and_unverified_lean() {
        let request = json!({
            "text": "claim Stability:\n  given drive u >= dissipation gamma\n  infer drive u >= dissipation gamma\n"
        });
        let bytes = process_ucalculus_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["claim"]["name"], "Stability");
        assert!(response["lean"]
            .as_str()
            .unwrap()
            .contains("UNVERIFIED PROOF OBLIGATION"));
        assert!(response["lean"].as_str().unwrap().contains("sorry"));
    }

    #[test]
    fn malformed_bft_request_is_rejected_as_json_error() {
        let error = process_bft_request(br#"{"peers": "not-an-array", "votes": []}"#).unwrap_err();
        assert!(error.contains("peers"));
    }

    #[test]
    fn proof_search_json_boundary_returns_direct_proof_step() {
        let request = json!({
            "claim": {
                "name": "A",
                "premises": [{"text": "x >= y", "normalized": "x ≥ y"}],
                "conclusion": "x >= y",
                "source": null,
                "status": "open",
                "tags": []
            }
        });
        let bytes = process_proof_search_request(&serde_json::to_vec(&request).unwrap()).unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["outcome"], "proved");
        assert_eq!(response["steps"][0]["rule"], "direct");
        assert_eq!(response["steps"][0]["from_premises"], json!(["x >= y"]));
    }
}
