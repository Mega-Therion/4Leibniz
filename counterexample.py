"""Bounded model search for transparent counterexample certificates.

This is a falsifier for the current relational fragment, not a complete theorem
prover. A witness is decisive for the searched integer model; no witness is
inconclusive.
"""
from __future__ import annotations
from dataclasses import asdict, dataclass
import hashlib, itertools, json, re
from proof_engine import _relation
from ucalculus import Claim

try:
    from archon_kernel_native import (
        counterexample_native_available,
        find_counterexample_native,
    )
except ImportError:
    find_counterexample_native = None

    def counterexample_native_available() -> bool:
        return False

@dataclass(frozen=True)
class Counterexample:
    outcome: str
    model: str
    bound: int
    assignment: dict[str, int]
    satisfied_premises: tuple[str, ...]
    violated_conclusion: str
    fingerprint: str
    explanation: str

def _terms(text: str) -> set[str]:
    relation = _relation(text)
    if not relation: return set()
    return {x for x in (relation[0], relation[2]) if not re.fullmatch(r"-?\d+", x)}

def _value(term: str, assignment: dict[str, int]) -> int:
    return int(term) if re.fullmatch(r"-?\d+", term) else assignment[term]

def _holds(text: str, assignment: dict[str, int]) -> bool | None:
    rel = _relation(text)
    if not rel: return None
    left, op, right = rel
    a, b = _value(left, assignment), _value(right, assignment)
    return {">=": a >= b, "<=": a <= b, ">": a > b, "<": a < b, "=": a == b}[op]

def _certify(claim: Claim, bound: int, assignment: dict[str, int]) -> Counterexample | None:
    premises = tuple(p.text for p in claim.premises)
    if any(_holds(p, assignment) is not True for p in premises): return None
    conclusion = _holds(claim.conclusion, assignment)
    if conclusion is not False: return None
    payload = json.dumps({"bound": bound, "assignment": assignment, "claim": claim.conclusion}, sort_keys=True).encode()
    return Counterexample("refuted", "integers", bound, assignment, premises, claim.conclusion,
                          hashlib.sha256(payload).hexdigest(),
                          "All declared premises hold, but the conclusion fails in the bounded integer model.")

def _find_reference(claim: Claim, max_bound: int = 3) -> Counterexample:
    """Preserved Python reference implementation for parity and oversized searches."""
    symbols = sorted(set().union(*(_terms(p.text) for p in claim.premises), _terms(claim.conclusion)))
    for bound in range(max_bound + 1):
        for values in itertools.product(range(-bound, bound + 1), repeat=len(symbols)):
            witness = _certify(claim, bound, dict(zip(symbols, values)))
            if witness:
                return witness
    return Counterexample(
        "no-witness",
        "integers",
        max_bound,
        {},
        tuple(p.text for p in claim.premises),
        claim.conclusion,
        "",
        "No counterexample was found within the declared bounded integer model; the claim is not proved.",
    )


def find(claim: Claim, max_bound: int = 3) -> Counterexample:
    """Use the native Archon falsifier when within its bounded work budget.

    A native budget refusal falls back to the Python reference. A no-witness
    result is always inconclusive and is never promoted to a proof.
    """
    if counterexample_native_available():
        try:
            result = find_counterexample_native(claim, max_bound)
        except ValueError as exc:
            if "native search work limit exceeded" in str(exc) or "search workload overflow" in str(exc):
                return _find_reference(claim, max_bound)
            raise
        return Counterexample(
            outcome=result["outcome"],
            model=result["model"],
            bound=int(result["bound"]),
            assignment={str(key): int(value) for key, value in result["assignment"].items()},
            satisfied_premises=tuple(result["satisfied_premises"]),
            violated_conclusion=result["violated_conclusion"],
            fingerprint=result["fingerprint"],
            explanation=result["explanation"],
        )
    return _find_reference(claim, max_bound)

def find_for_claim(claim: Claim, max_bound: int = 3) -> dict:
    return asdict(find(claim, max_bound))
