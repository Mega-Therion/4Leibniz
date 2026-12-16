"""Phase 9 ordered hash-chain log model.

The Rust Archon Kernel owns append/recovery hashing when its native library is
loaded. This remains an in-memory log primitive; persistent storage, replication,
and consensus durability are supplied by the host runtime.
"""
from __future__ import annotations

from dataclasses import asdict, dataclass
import hashlib
import json

try:
    from archon_kernel_native import (
        durable_log_call_native,
        durable_log_native_available,
    )
except ImportError:
    durable_log_call_native = None

    def durable_log_native_available() -> bool:
        return False


@dataclass(frozen=True)
class LogEntry:
    sequence: int
    proposal_id: str
    payload: dict
    previous_hash: str
    entry_hash: str


def _digest(sequence, proposal_id, payload, previous_hash):
    body = json.dumps(
        {
            "sequence": sequence,
            "proposal_id": proposal_id,
            "payload": payload,
            "previous_hash": previous_hash,
        },
        sort_keys=True,
        separators=(",", ":"),
    )
    return hashlib.sha256(body.encode()).hexdigest()


class OrderedLog:
    def __init__(self, entries=()):
        self.entries = []
        self.recover(entries)

    @property
    def head(self):
        return self.entries[-1] if self.entries else None

    def append(self, proposal_id, payload, sequence=None):
        if durable_log_native_available():
            result = durable_log_call_native(
                "append",
                entries=self.entries,
                proposal_id=proposal_id,
                payload=payload,
                sequence=sequence,
            )
            entry = LogEntry(**result["entry"])
            self.entries = [
                LogEntry(**raw) for raw in result["snapshot"]["entries"]
            ]
            return entry

        expected = len(self.entries) + 1
        if sequence is not None and sequence != expected:
            raise ValueError("sequence gap or replay")
        previous = self.head.entry_hash if self.head else "0" * 64
        digest = _digest(expected, proposal_id, payload, previous)
        entry = LogEntry(expected, proposal_id, payload, previous, digest)
        self.entries.append(entry)
        return entry

    def recover(self, entries):
        normalized = [
            asdict(raw) if isinstance(raw, LogEntry) else dict(raw)
            for raw in entries
        ]
        if durable_log_native_available():
            result = durable_log_call_native("recover", entries=normalized)
            self.entries = [
                LogEntry(**raw) for raw in result["snapshot"]["entries"]
            ]
            return

        recovered = []
        for raw in normalized:
            item = LogEntry(**raw)
            expected = len(recovered) + 1
            if item.sequence != expected:
                raise ValueError("non-contiguous log")
            expected_previous = (
                recovered[-1].entry_hash if recovered else "0" * 64
            )
            if (
                item.previous_hash != expected_previous
                or item.entry_hash
                != _digest(
                    item.sequence,
                    item.proposal_id,
                    item.payload,
                    item.previous_hash,
                )
            ):
                raise ValueError("corrupt log entry")
            recovered.append(item)
        self.entries = recovered

    def snapshot(self):
        if durable_log_native_available():
            return durable_log_call_native(
                "snapshot", entries=self.entries
            )["snapshot"]
        return {
            "last_sequence": len(self.entries),
            "head_hash": self.head.entry_hash if self.head else "0" * 64,
            "entries": [asdict(entry) for entry in self.entries],
        }

    def to_json(self):
        return json.dumps(self.snapshot(), sort_keys=True)
