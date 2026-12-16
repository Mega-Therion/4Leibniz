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
