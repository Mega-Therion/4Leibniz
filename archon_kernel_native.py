"""ctypes client for the Archon Kernel cdylib.

Set ARCHON_KERNEL_LIBRARY to an explicit shared-library path, or place the
release library at archon_kernel/target/release/libarchon_kernel.so.
"""
from __future__ import annotations

import ctypes
from dataclasses import asdict, is_dataclass
import json
import os
from collections.abc import Mapping
from pathlib import Path

_MAX_REQUEST_BYTES = 1_048_576
_MAX_OUTPUT_BYTES = 4_194_304


def _library_candidates():
    explicit = os.environ.get("ARCHON_KERNEL_LIBRARY")
    if explicit:
        yield Path(explicit)
    root = Path(__file__).resolve().parent
    for name in ("libarchon_kernel.so", "libarchon_kernel.dylib", "archon_kernel.dll"):
        yield root / "archon_kernel" / "target" / "release" / name
        yield root / "archon_kernel" / "target" / "debug" / name
        yield root / "target" / "release" / name


def _load_library():
    for path in _library_candidates():
        if not path.is_file():
            continue
        try:
            library = ctypes.CDLL(str(path))
            library.archon_kernel_abi_version.argtypes = []
            library.archon_kernel_abi_version.restype = ctypes.c_uint32
            library.archon_bft_decide_json.argtypes = [
                ctypes.POINTER(ctypes.c_uint8),
                ctypes.c_size_t,
                ctypes.POINTER(ctypes.c_uint8),
                ctypes.c_size_t,
            ]
            library.archon_bft_decide_json.restype = ctypes.c_ssize_t
            library.archon_multiprover_aggregate_json.argtypes = [
                ctypes.POINTER(ctypes.c_uint8),
                ctypes.c_size_t,
                ctypes.POINTER(ctypes.c_uint8),
                ctypes.c_size_t,
            ]
            library.archon_multiprover_aggregate_json.restype = ctypes.c_ssize_t
            library.archon_groth16_verify_json.argtypes = [
                ctypes.POINTER(ctypes.c_uint8),
                ctypes.c_size_t,
                ctypes.POINTER(ctypes.c_uint8),
                ctypes.c_size_t,
            ]
            library.archon_groth16_verify_json.restype = ctypes.c_ssize_t
            try:
                library.archon_cross_shard_atomic_commit_json.argtypes = [
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                ]
                library.archon_cross_shard_atomic_commit_json.restype = ctypes.c_ssize_t
                library.archon_cross_shard_recover_json.argtypes = [
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                ]
                library.archon_cross_shard_recover_json.restype = ctypes.c_ssize_t
            except AttributeError:
                # Older ABI-compatible builds still expose BFT/ZK/multi-prover.
                library.archon_cross_shard_atomic_commit_json = None
                library.archon_cross_shard_recover_json = None
            try:
                library.archon_consensus_reach_json.argtypes = [
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                ]
                library.archon_consensus_reach_json.restype = ctypes.c_ssize_t
            except AttributeError:
                library.archon_consensus_reach_json = None
            try:
                library.archon_ucalculus_compile_json.argtypes = [
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                ]
                library.archon_ucalculus_compile_json.restype = ctypes.c_ssize_t
            except AttributeError:
                library.archon_ucalculus_compile_json = None
            try:
                library.archon_counterexample_find_json.argtypes = [
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                ]
                library.archon_counterexample_find_json.restype = ctypes.c_ssize_t
            except AttributeError:
                library.archon_counterexample_find_json = None
            try:
                library.archon_durable_log_json.argtypes = [
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                ]
                library.archon_durable_log_json.restype = ctypes.c_ssize_t
            except AttributeError:
                library.archon_durable_log_json = None
            try:
                library.archon_proof_search_json.argtypes = [
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                    ctypes.POINTER(ctypes.c_uint8),
                    ctypes.c_size_t,
                ]
                library.archon_proof_search_json.restype = ctypes.c_ssize_t
            except AttributeError:
                library.archon_proof_search_json = None
            if library.archon_kernel_abi_version() != 1:
                continue
            return library
        except (OSError, AttributeError):
            continue
    return None


_LIBRARY = _load_library()


def native_available() -> bool:
    """Return whether a compatible native Archon Kernel library is loaded."""
    return _LIBRARY is not None


def _mapping(value, fields):
    if isinstance(value, Mapping):
        return dict(value)
    if is_dataclass(value):
        return asdict(value)
    return {name: getattr(value, name) for name in fields}


def decide_bft_native(peers, votes, fault_tolerance=1, threshold=2 / 3):
    """Call the Rust BFT engine and return the reference-compatible result dict."""
    if _LIBRARY is None:
        raise RuntimeError("Archon Kernel native shared library is unavailable")

    peer_fields = ("node_id", "weight", "reputation", "faulty")
    vote_fields = ("node_id", "proposal_hash", "status", "round", "nonce")
    request = {
        "peers": [_mapping(peer, peer_fields) for peer in peers],
        "votes": [_mapping(vote, vote_fields) for vote in votes],
        "fault_tolerance": fault_tolerance,
        "threshold": threshold,
    }
    encoded = json.dumps(request, separators=(",", ":"), ensure_ascii=True).encode("utf-8")
    if not encoded or len(encoded) > _MAX_REQUEST_BYTES:
        raise ValueError("BFT native request is empty or exceeds the 1 MiB ABI bound")

    input_buffer = (ctypes.c_uint8 * len(encoded)).from_buffer_copy(encoded)
    output_buffer = (ctypes.c_uint8 * _MAX_OUTPUT_BYTES)()
    result_len = _LIBRARY.archon_bft_decide_json(
        input_buffer, len(encoded), output_buffer, len(output_buffer)
    )
    if result_len < 0:
        raise RuntimeError(f"Archon Kernel native ABI rejected the request (code {result_len})")

    result = json.loads(bytes(output_buffer[:result_len]).decode("utf-8"))
    if "error" in result:
        raise ValueError(f"Archon Kernel BFT request failed: {result['error']}")
    return result


def aggregate_proof_reports_native(reports, required=2, require_independent=True):
    """Call the Rust multi-prover aggregator and return its reference result dict."""
    if _LIBRARY is None:
        raise RuntimeError("Archon Kernel native shared library is unavailable")

    report_fields = (
        "prover_id",
        "artifact_digest",
        "status",
        "independent_kernel",
        "signature_verified",
        "rationale",
    )
    request = {
        "reports": [_mapping(report, report_fields) for report in reports],
        "required": required,
        "require_independent": require_independent,
    }
    encoded = json.dumps(request, separators=(",", ":"), ensure_ascii=True).encode("utf-8")
    if not encoded or len(encoded) > _MAX_REQUEST_BYTES:
        raise ValueError("multi-prover native request is empty or exceeds the 1 MiB ABI bound")

    input_buffer = (ctypes.c_uint8 * len(encoded)).from_buffer_copy(encoded)
    output_buffer = (ctypes.c_uint8 * _MAX_OUTPUT_BYTES)()
    result_len = _LIBRARY.archon_multiprover_aggregate_json(
        input_buffer, len(encoded), output_buffer, len(output_buffer)
    )
    if result_len < 0:
        raise RuntimeError(f"Archon Kernel native ABI rejected the request (code {result_len})")

    result = json.loads(bytes(output_buffer[:result_len]).decode("utf-8"))
    if "error" in result:
        raise ValueError(f"Archon Kernel multi-prover request failed: {result['error']}")
    return result


def verify_groth16_native(proof, public_signals, verification_key, circuits_dir, npx="npx"):
    """Run the Rust Groth16 gate and snarkjs backend through the native ABI."""
    if _LIBRARY is None:
        raise RuntimeError("Archon Kernel native shared library is unavailable")

    request = {
        "proof": proof,
        "public_signals": public_signals,
        "verification_key": verification_key,
        "circuits_dir": str(circuits_dir),
        "npx": npx,
    }
    encoded = json.dumps(request, separators=(",", ":"), ensure_ascii=True).encode("utf-8")
    if not encoded or len(encoded) > _MAX_REQUEST_BYTES:
        raise ValueError("Groth16 native request is empty or exceeds the 1 MiB ABI bound")

    input_buffer = (ctypes.c_uint8 * len(encoded)).from_buffer_copy(encoded)
    output_buffer = (ctypes.c_uint8 * _MAX_OUTPUT_BYTES)()
    result_len = _LIBRARY.archon_groth16_verify_json(
        input_buffer, len(encoded), output_buffer, len(output_buffer)
    )
    if result_len < 0:
        raise RuntimeError(f"Archon Kernel native ABI rejected the request (code {result_len})")

    result = json.loads(bytes(output_buffer[:result_len]).decode("utf-8"))
    if "error" in result:
        raise ValueError(f"Archon Kernel Groth16 request failed: {result['error']}")
    return result


def cross_shard_native_available() -> bool:
    """Return whether this loaded cdylib exposes the Phase 10 native API."""
    return (
        _LIBRARY is not None
        and getattr(_LIBRARY, "archon_cross_shard_atomic_commit_json", None) is not None
        and getattr(_LIBRARY, "archon_cross_shard_recover_json", None) is not None
    )


def _call_cross_shard(function, request, operation):
    if function is None:
        raise RuntimeError("Archon Kernel native cross-shard API is unavailable")
    encoded = json.dumps(
        request, separators=(",", ":"), ensure_ascii=True
    ).encode("utf-8")
    if not encoded or len(encoded) > _MAX_REQUEST_BYTES:
        raise ValueError(
            f"{operation} native request is empty or exceeds the 1 MiB ABI bound"
        )

    input_buffer = (ctypes.c_uint8 * len(encoded)).from_buffer_copy(encoded)
    output_buffer = (ctypes.c_uint8 * _MAX_OUTPUT_BYTES)()
    result_len = function(
        input_buffer, len(encoded), output_buffer, len(output_buffer)
    )
    if result_len < 0:
        raise RuntimeError(
            f"Archon Kernel native {operation} ABI rejected the request "
            f"(code {result_len})"
        )

    result = json.loads(bytes(output_buffer[:result_len]).decode("utf-8"))
    if "error" in result:
        raise ValueError(f"Archon Kernel native {operation} failed: {result['error']}")
    return result


def _shard_to_native(shard):
    from dataclasses import asdict, is_dataclass

    entries = [
        asdict(entry) if is_dataclass(entry) else dict(entry)
        for entry in shard.log.entries
    ]
    return {
        "shard_id": shard.shard_id,
        "state": dict(shard.state),
        "prepared": dict(shard.prepared),
        "log_entries": entries,
    }


def atomic_commit_cross_shard_native(txid, shards, writes_by_shard, reachable=None):
    """Run Phase 10 atomic_commit in Rust without mutating the Python objects."""
    if not cross_shard_native_available():
        raise RuntimeError("Archon Kernel native cross-shard API is unavailable")
    request = {
        "txid": txid,
        "shards": [_shard_to_native(shard) for shard in shards.values()],
        "writes_by_shard": {
            shard_id: dict(writes)
            for shard_id, writes in writes_by_shard.items()
        },
    }
    if reachable is not None:
        request["reachable"] = list(reachable)
    return _call_cross_shard(
        _LIBRARY.archon_cross_shard_atomic_commit_json,
        request,
        "cross-shard atomic commit",
    )


def recover_cross_shard_native(txid, shards, decision):
    """Run Phase 10 recover_in_doubt in Rust without mutating Python objects."""
    if not cross_shard_native_available():
        raise RuntimeError("Archon Kernel native cross-shard API is unavailable")
    request = {
        "txid": txid,
        "decision": decision,
        "shards": [_shard_to_native(shard) for shard in shards.values()],
    }
    return _call_cross_shard(
        _LIBRARY.archon_cross_shard_recover_json,
        request,
        "cross-shard recovery",
    )

def _call_native_json(function, request, operation):
    if function is None:
        raise RuntimeError(f"Archon Kernel native {operation} API is unavailable")
    encoded = json.dumps(
        request, separators=(",", ":"), ensure_ascii=True
    ).encode("utf-8")
    if not encoded or len(encoded) > _MAX_REQUEST_BYTES:
        raise ValueError(
            f"{operation} native request is empty or exceeds the 1 MiB ABI bound"
        )
    input_buffer = (ctypes.c_uint8 * len(encoded)).from_buffer_copy(encoded)
    output_buffer = (ctypes.c_uint8 * _MAX_OUTPUT_BYTES)()
    result_len = function(
        input_buffer, len(encoded), output_buffer, len(output_buffer)
    )
    if result_len < 0:
        raise RuntimeError(
            f"Archon Kernel native {operation} ABI rejected the request "
            f"(code {result_len})"
        )
    result = json.loads(bytes(output_buffer[:result_len]).decode("utf-8"))
    if "error" in result:
        raise ValueError(f"Archon Kernel native {operation} failed: {result['error']}")
    return result


def consensus_native_available() -> bool:
    """Return whether the loaded cdylib exposes native weighted consensus."""
    return (
        _LIBRARY is not None
        and getattr(_LIBRARY, "archon_consensus_reach_json", None) is not None
    )


def reach_consensus_native(peers, votes, threshold=2 / 3):
    """Call the native weighted consensus primitive and return its result dict."""
    if not consensus_native_available():
        raise RuntimeError("Archon Kernel native consensus API is unavailable")
    peer_fields = ("node_id", "weight", "capabilities")
    vote_fields = ("node_id", "proposal_hash", "status", "rationale")
    request = {
        "peers": [_mapping(peer, peer_fields) for peer in peers],
        "votes": [_mapping(vote, vote_fields) for vote in votes],
        "threshold": threshold,
    }
    return _call_native_json(
        _LIBRARY.archon_consensus_reach_json, request, "weighted consensus"
    )


def ucalculus_native_available() -> bool:
    """Return whether the loaded cdylib exposes the Universal Calculus compiler."""
    return (
        _LIBRARY is not None
        and getattr(_LIBRARY, "archon_ucalculus_compile_json", None) is not None
    )


def compile_ucalculus_native(text):
    """Compile a Universal Calculus claim with the native parser and typed IR."""
    if not ucalculus_native_available():
        raise RuntimeError("Archon Kernel native Universal Calculus API is unavailable")
    return _call_native_json(
        _LIBRARY.archon_ucalculus_compile_json,
        {"text": text},
        "Universal Calculus compile",
    )


def proof_search_native(claim):
    """Run the native relational proof-search engine for a Universal Calculus claim."""
    if _LIBRARY is None or getattr(_LIBRARY, "archon_proof_search_json", None) is None:
        raise RuntimeError("Archon Kernel native proof-search API is unavailable")
    claim_value = _mapping(
        claim,
        ("name", "premises", "conclusion", "source", "status", "tags"),
    )
    return _call_native_json(
        _LIBRARY.archon_proof_search_json,
        {"claim": claim_value},
        "proof search",
    )


def proof_search_native_available() -> bool:
    """Return whether the loaded cdylib exposes native relational proof search."""
    return (
        _LIBRARY is not None
        and getattr(_LIBRARY, "archon_proof_search_json", None) is not None
    )


def durable_log_native_available() -> bool:
    """Return whether the loaded cdylib exposes the ordered hash-chain log ABI."""
    return (
        _LIBRARY is not None
        and getattr(_LIBRARY, "archon_durable_log_json", None) is not None
    )


def durable_log_call_native(operation, entries=(), proposal_id=None, payload=None, sequence=None):
    """Invoke the native ordered-log operation with serialized Python entries."""
    if not durable_log_native_available():
        raise RuntimeError("Archon Kernel native durable-log API is unavailable")
    request = {
        "operation": operation,
        "entries": [
            asdict(entry) if is_dataclass(entry) else dict(entry)
            for entry in entries
        ],
    }
    if proposal_id is not None:
        request["proposal_id"] = proposal_id
    if payload is not None:
        request["payload"] = payload
    if sequence is not None:
        request["sequence"] = sequence
    return _call_native_json(
        _LIBRARY.archon_durable_log_json,
        request,
        "durable ordered log",
    )


def counterexample_native_available() -> bool:
    """Return whether the loaded cdylib exposes bounded native counterexample search."""
    return (
        _LIBRARY is not None
        and getattr(_LIBRARY, "archon_counterexample_find_json", None) is not None
    )


def find_counterexample_native(claim, max_bound=3):
    """Run bounded integer counterexample search through the native C ABI."""
    if not counterexample_native_available():
        raise RuntimeError("Archon Kernel native counterexample API is unavailable")
    claim_value = _mapping(
        claim,
        ("name", "premises", "conclusion", "source", "status", "tags"),
    )
    return _call_native_json(
        _LIBRARY.archon_counterexample_find_json,
        {"claim": claim_value, "max_bound": max_bound},
        "counterexample search",
    )
