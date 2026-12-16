#ifndef ARCHON_KERNEL_H
#define ARCHON_KERNEL_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Incompatible C ABI changes require an ABI version increment. */
uint32_t archon_kernel_abi_version(void);

/* Bounded direct-premise/transitivity proof search (not a Lean proof). */
intptr_t archon_proof_search_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Native weighted consensus primitive. */
intptr_t archon_consensus_reach_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Universal Calculus parser, typed IR compiler, and unverified Lean skeleton. */
intptr_t archon_ucalculus_compile_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Execute the native Phase 10 cross-shard prepare/commit coordinator. */
intptr_t archon_cross_shard_atomic_commit_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Resolve prepared Phase 10 shard transactions using a coordinator decision. */
intptr_t archon_cross_shard_recover_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/*
 * Execute the native BFT decision engine.
 * Returns the JSON response length. Negative values indicate invalid buffers
 * or a too-small output buffer (the required capacity is returned negated).
 * JSON request/result errors are returned as a JSON object with an "error".
 *
 * Safety: input and output must point to valid memory for their declared
 * lengths and remain valid for the duration of the call.
 */
intptr_t archon_bft_decide_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Bounded integer-model counterexample search; no-witness is not proof. */
intptr_t archon_counterexample_find_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Native ordered hash-chain log: append, recover, or snapshot. */
intptr_t archon_durable_log_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Execute native multi-prover evidence aggregation. */
intptr_t archon_multiprover_aggregate_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

/* Run the Rust Groth16 validation gate and its snarkjs verification backend. */
intptr_t archon_groth16_verify_json(
    const uint8_t *input,
    size_t input_len,
    uint8_t *output,
    size_t output_capacity
);

#ifdef __cplusplus
}
#endif

#endif /* ARCHON_KERNEL_H */
