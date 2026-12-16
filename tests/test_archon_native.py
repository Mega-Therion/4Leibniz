"""Native Rust BFT integration tests.

Run after building archon_kernel with ARCHON_KERNEL_LIBRARY set to the cdylib.
"""
import json
import unittest

from archon_kernel_native import (
    consensus_native_available,
    counterexample_native_available,
    cross_shard_native_available,
    durable_log_native_available,
    native_available,
    proof_search_native_available,
    ucalculus_native_available,
)
from bft import BFTPeer, BFTVote, decide
from multiprover import ProofReport, aggregate
from zk_verify import verify_groth16


@unittest.skipUnless(native_available(), "Archon Kernel cdylib is not loaded")
class NativeBFTTests(unittest.TestCase):
    def test_honest_four_node_quorum_matches_python_golden_hash(self):
        peers = [BFTPeer(f"n{i}") for i in range(4)]
        votes = [BFTVote(f"n{i}", "p", "proven") for i in range(4)]

        result = decide(peers, votes)

        self.assertTrue(result["accepted"])
        self.assertEqual(result["status"], "proven")
        self.assertEqual(result["proposal_hash"], "7dd7aa715f08d4751f67f18d546835edbc34babbc5322810d329a0a2fbabe8da")
        self.assertEqual(result["quorum_weight"], 4)
        self.assertEqual(result["required_weight"], 3)
        self.assertEqual([item["delta"] for item in result["incentives"]], [1, 1, 1, 1])

    def test_multi_prover_matches_python_golden_receipt(self):
        reports = [
            ProofReport("a", "d", "proven", True, True),
            ProofReport("b", "d", "proven", True, True),
            ProofReport("c", "d", "proven", False, True),
        ]

        result = aggregate(reports)

        self.assertTrue(result["accepted"])
        self.assertEqual(result["status"], "proven")
        self.assertEqual(result["independent_kernel_reports"], 2)
        self.assertEqual(result["receipt"], "3d3dcc432341bae68287f2c33e87ee261acc3a890e544a2a6e5162a7af7cb7a1")

    def test_groth16_native_gate_returns_malformed_before_backend_spawn(self):
        result = verify_groth16({}, [], {})

        self.assertFalse(result["verified"])
        self.assertEqual(result["status"], "malformed")
        self.assertIn("proof missing", result["reason"])

    def test_equivocation_withholds_quorum_and_penalizes_only_equivocator(self):
        peers = [BFTPeer(f"n{i}") for i in range(4)]
        votes = [
            BFTVote("n0", "p", "proven"),
            BFTVote("n0", "p", "open"),
            BFTVote("n1", "p", "proven"),
            BFTVote("n2", "p", "proven"),
            BFTVote("n3", "p", "proven"),
        ]

        result = decide(peers, votes)

        self.assertFalse(result["accepted"])
        self.assertEqual(result["equivocations"], ["n0"])
        incentives = {item["node_id"]: item["delta"] for item in result["incentives"]}
        self.assertEqual(incentives["n0"], -10)
        self.assertEqual(incentives["n1"], 0)
        self.assertEqual(incentives["n2"], 0)
        self.assertEqual(incentives["n3"], 0)


class NativeCrossShardTests(unittest.TestCase):
    @unittest.skipUnless(
        cross_shard_native_available(),
        "Archon Kernel native cross-shard API is not loaded",
    )
    def test_cross_shard_commit_matches_python_reference(self):
        from cross_shard import (
            Shard,
            _atomic_commit_reference,
            atomic_commit,
        )

        reference_shards = {
            "a": Shard("a", {"balance": 10}),
            "b": Shard("b", {"balance": 20}),
        }
        native_shards = {
            "a": Shard("a", {"balance": 10}),
            "b": Shard("b", {"balance": 20}),
        }
        writes = {"a": {"balance": 7}, "b": {"balance": 23}}

        expected = _atomic_commit_reference("tx-1", reference_shards, writes)
        observed = atomic_commit("tx-1", native_shards, writes)

        self.assertEqual(set(observed), set(expected))
        for key in sorted(expected):
            self.assertEqual(observed[key], expected[key], f"Universal Calculus mismatch in {key}")
        for shard_id in reference_shards:
            self.assertEqual(
                native_shards[shard_id].snapshot(),
                reference_shards[shard_id].snapshot(),
            )
            self.assertEqual(
                native_shards[shard_id].prepared,
                reference_shards[shard_id].prepared,
            )

    @unittest.skipUnless(
        cross_shard_native_available(),
        "Archon Kernel native cross-shard API is not loaded",
    )
    def test_cross_shard_failed_prepare_matches_python_reference(self):
        from cross_shard import Shard, _atomic_commit_reference, atomic_commit

        reference_shards = {
            "a": Shard("a", {"balance": 10}),
            "b": Shard("b", {}),
        }
        native_shards = {
            "a": Shard("a", {"balance": 10}),
            "b": Shard("b", {}),
        }
        writes = {"a": {"balance": 7}, "b": {"new_key": None}}

        expected = _atomic_commit_reference("tx-2", reference_shards, writes)
        observed = atomic_commit("tx-2", native_shards, writes)

        self.maxDiff = None
        self.assertEqual(observed, expected)
        self.assertEqual(native_shards["a"].snapshot(), reference_shards["a"].snapshot())
        self.assertEqual(native_shards["a"].prepared, reference_shards["a"].prepared)

    @unittest.skipUnless(
        cross_shard_native_available(),
        "Archon Kernel native cross-shard API is not loaded",
    )

    def test_cross_shard_recovery_matches_python_reference(self):
        from cross_shard import (
            Shard,
            _recover_in_doubt_reference,
            recover_in_doubt,
        )

        reference_shards = {"a": Shard("a", {"balance": 10})}
        native_shards = {"a": Shard("a", {"balance": 10})}
        for shards in (reference_shards, native_shards):
            shard = shards["a"]
            shard.prepared["tx-3"] = {
                "writes": {"balance": 9},
                "digest": "prepared-digest",
                "phase": "prepared",
            }

        expected = _recover_in_doubt_reference("tx-3", reference_shards, "commit")
        observed = recover_in_doubt("tx-3", native_shards, "commit")

        for key in expected:
            self.assertEqual(observed[key], expected[key], f"native/Python mismatch in {key}")
        self.assertEqual(native_shards["a"].snapshot(), reference_shards["a"].snapshot())
        self.assertEqual(native_shards["a"].prepared, reference_shards["a"].prepared)


@unittest.skipUnless(
    native_available() and consensus_native_available(),
    "Archon Kernel native consensus API is not loaded",
)
class NativeConsensusTests(unittest.TestCase):
    def test_weighted_consensus_matches_python_reference(self):
        from consensus import Peer, Vote, _reach_consensus_reference, reach_consensus

        peers = [Peer("a"), Peer("b"), Peer("c")]
        votes = [
            Vote("a", "p", "derived"),
            Vote("b", "p", "derived"),
            Vote("c", "p", "open"),
        ]
        expected = _reach_consensus_reference(peers, votes, 2 / 3)
        observed = reach_consensus(peers, votes, 2 / 3)
        self.assertEqual(observed, expected)


@unittest.skipUnless(
    native_available() and ucalculus_native_available(),
    "Archon Kernel native Universal Calculus API is not loaded",
)
class NativeUniversalCalculusTests(unittest.TestCase):
    def test_native_parser_ir_and_lean_output_match_python_reference(self):
        from ucalculus import _compile_text_reference, compile_text

        source = """claim Stability:
  given drive u >= dissipation gamma
  given gamma >= continuity_floor
  infer u >= continuity_floor
  source: Harmonia Praestabilita
  tag: physics, logic
"""
        expected = json.loads(json.dumps(_compile_text_reference(source)))
        observed = compile_text(source)
        for key in expected:
            self.assertEqual(observed[key], expected[key], f"native/Python mismatch in {key}")


@unittest.skipUnless(
    native_available() and proof_search_native_available(),
    "Archon Kernel native proof-search API is not loaded",
)
class NativeProofSearchTests(unittest.TestCase):
    def test_direct_and_transitive_search_match_python_reference(self):
        from proof_engine import _search_reference, search
        from ucalculus import Claim, Premise

        claim = Claim(
            name="Stability",
            premises=(
                Premise("a >= b", "a ≥ b"),
                Premise("b >= c", "b ≥ c"),
            ),
            conclusion="a >= c",
            source=None,
            status="open",
            tags=(),
        )
        self.assertEqual(search(claim), _search_reference(claim))



@unittest.skipUnless(
    native_available() and durable_log_native_available(),
    "Archon Kernel native durable-log API is not loaded",
)
class NativeDurableLogTests(unittest.TestCase):
    def test_append_snapshot_and_recovery_match_python_hash_chain(self):
        from durable_log import OrderedLog, _digest

        log = OrderedLog()
        first_payload = {
            "writes": {"balance": 10, "memo": "café"},
            "phase": "commit",
        }
        first = log.append("tx-1", first_payload)
        self.assertEqual(
            first.entry_hash,
            "cde6ecb30822b8ee27de293f89c2ff3ab7d888bf9610f52635baaba207afea36",
        )
        self.assertEqual(
            first.entry_hash,
            _digest(1, "tx-1", first_payload, "0" * 64),
        )

        second_payload = {"phase": "commit", "writes": {"balance": 20}}
        second = log.append("tx-2", second_payload)
        self.assertEqual(
            second.entry_hash,
            _digest(2, "tx-2", second_payload, first.entry_hash),
        )

        snapshot = log.snapshot()
        self.assertEqual(snapshot["last_sequence"], 2)
        restored = OrderedLog(snapshot["entries"])
        self.assertEqual(restored.snapshot(), snapshot)
        self.assertEqual(restored.head.entry_hash, second.entry_hash)

    def test_native_log_rejects_sequence_replay_and_tampered_recovery(self):
        from durable_log import OrderedLog

        log = OrderedLog()
        log.append("tx-1", {"balance": 1})
        with self.assertRaisesRegex(ValueError, "sequence gap or replay"):
            log.append("tx-2", {"balance": 2}, sequence=3)

        corrupted = log.snapshot()["entries"]
        corrupted[0]["payload"] = {"balance": 999}
        with self.assertRaisesRegex(ValueError, "corrupt log entry"):
            OrderedLog(corrupted)


@unittest.skipUnless(
    native_available() and counterexample_native_available(),
    "Archon Kernel native counterexample API is not loaded",
)
class NativeCounterexampleTests(unittest.TestCase):
    def test_counterexample_witness_matches_python_reference(self):
        from counterexample import _find_reference, find
        from ucalculus import Claim, Premise

        claim = Claim(
            name="Strictness",
            premises=(Premise("x >= y", "x ≥ y"),),
            conclusion="x > y",
            source=None,
            status="open",
            tags=(),
        )
        self.assertEqual(find(claim, 3), _find_reference(claim, 3))
        result = find(claim, 3)
        self.assertEqual(result.outcome, "refuted")
        self.assertEqual(result.bound, 0)
        self.assertEqual(result.fingerprint,
            "87cf2473ebb40c8ce85a43321ef9100035aad16e8610628b6b60649b1f7a01e8")

    def test_no_witness_remains_inconclusive_and_matches_reference(self):
        from counterexample import _find_reference, find
        from ucalculus import Claim, Premise

        claim = Claim(
            name="Transitivity",
            premises=(
                Premise("x >= y", "x ≥ y"),
                Premise("y >= z", "y ≥ z"),
            ),
            conclusion="x >= z",
            source=None,
            status="open",
            tags=(),
        )
        result = find(claim, 3)
        self.assertEqual(result, _find_reference(claim, 3))
        self.assertEqual(result.outcome, "no-witness")
        self.assertIn("not proved", result.explanation)

    def test_native_search_budget_is_fail_closed(self):
        from counterexample import find
        from ucalculus import Claim, Premise

        claim = Claim(
            name="Budget",
            premises=(Premise("x >= y", "x ≥ y"),),
            conclusion="x > y",
            source=None,
            status="open",
            tags=(),
        )
        with self.assertRaisesRegex(ValueError, "native search work limit exceeded"):
            find(claim, 100)

    def test_native_result_handles_arbitrary_precision_literal_comparison(self):
        from counterexample import _find_reference, find
        from ucalculus import Claim, Premise

        claim = Claim(
            name="LargeLiteral",
            premises=(
                Premise("x > 9223372036854775808", "x > 9223372036854775808"),
            ),
            conclusion="x < 0",
            source=None,
            status="open",
            tags=(),
        )
        self.assertEqual(find(claim, 3), _find_reference(claim, 3))

if __name__ == "__main__":
    unittest.main()
