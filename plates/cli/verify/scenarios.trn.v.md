# cli/verify/scenarios

Self-hosted verification scenario runners (extremal budget stress, Mermaid `flowchart` topology,
Mermaid `stateDiagram-v2` FSM grids, algebraic/round-trip properties, multi-seed chaos
simulations, typed/sequence/assert calls, range-sampled oracle properties, stateful virtual-host
scenarios, and `## Expect Failure` evaluation) executing target Wasm modules via
`(host wasm.exec ...)` protocol v2.

## Permissions
- Only: `alloc, fs, wasm`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/http` (allow: `alloc`)

## Limits
- Overflow: checked
- Max fn params: <= 8
- Max fn branches: <= 30
- Max loop depth: <= 3
- Max fn lines: <= 150
- Max file lines: <= 600

## Behavior

### `run_budget_stress(wasm: bytes, req_tlv: bytes) -> bytes`

Synthesizes extremal boundary tuples via `compiler/spec_verify::synthesize_extremal_corners` for each
export in `req_tlv`, executes them via `wasm.exec` v2, enforces `max_fuel` / `max_arena_bytes`, and
returns `[0, u32 passed, i64 peak_fuel, u32 peak_arena, u32 fail_cnt, ...]` or `[1, u32_str err]`.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `run_budget_stress_exports(wasm: bytes, req_tlv: bytes) -> bytes`

Runs extremal boundary budget stress probes directly from `[24B budget_hdr, u32 exports_tlv]`
(using the exact `spec_verify` export TLV layout produced by `cli/verify/driver`), avoiding
any Rust-side re-hydration or re-encoding of expanded `requires` clauses.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `run_mermaid_topology(req_tlv: bytes) -> bytes`

Verifies a closed-world Mermaid `flowchart` (`## Topology`) via
`compiler/plate_linker::verify_topology_edges` and returns the standard scenario result envelope.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_mermaid_fsm(wasm: bytes, req_tlv: bytes) -> bytes`

Plans a Mermaid `stateDiagram-v2` transition grid via `compiler/plate_linker::plan_fsm_verification`,
executes every `(state, event)` pair and optional terminal predicate via `wasm.exec` v2, checks
return-mode expectations and resource budgets, and returns the standard scenario result envelope.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_algebraic_property(wasm: bytes, req_tlv: bytes) -> bytes`

Generates deterministic fuzz batches via `compiler/spec_verify::generate_fuzz_batch`, evaluates LHS
and RHS via the resumable `compiler/orchestrator::eval_prop_step` trampoline over `wasm.exec` v2,
compares results via `compiler/orchestrator::compare_prop_vals`, and returns the standard scenario
result envelope.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_simulate_scenario(wasm: bytes, req_tlv: bytes) -> bytes`

Runs a multi-seed deterministic chaos simulation (`0..seeds`) with virtual-host givens via
`wasm.exec` v2, verifies replay determinism on seed 0, compares return values via
`compiler/orchestrator::compare_prop_vals`, enforces budgets, and returns the standard scenario
result envelope.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_typed_steps(wasm: bytes, req_tlv: bytes) -> bytes`

Failed assertions carry the same replay seed used to run the typed step.

Executes one or more independent or sequential typed call steps (`AssertEq`, `TypedCall`, and
`Sequence`) via `wasm.exec` v2, comparing return values via `compiler/orchestrator::compare_prop_vals`
and optional `stdout` bytes, enforcing budgets, and returning the standard scenario result envelope.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `run_range_property(wasm: bytes, req_tlv: bytes) -> bytes`

Generates deterministic range samples via `compiler/spec_values::sample_range`, evaluates canonical
prefix S-expression argument and expected-value oracles via `compiler/spec_values::eval_oracle_sexpr`,
executes each sample via `wasm.exec` v2, enforces budgets with witnesses, and returns the standard
scenario result envelope.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_stateful_scenario(wasm: bytes, req_tlv: bytes) -> bytes`

Executes a single- or multi-step stateful `#### Scenario:` fixture against persistent deterministic
virtual-host state (`SimDb`, `SimFs`, `SimHttp`, virtual clock) via `wasm.exec` v2, evaluating all
return/status/stdout/db/fs/http assertions and resource budgets, and returning the standard scenario
result envelope.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `eval_expect_failure(req_tlv: bytes) -> bytes`

A fuzz property failure matches the canonical `scenario` stage.

Evaluates a `## Expect Failure` contract (`stage`, optional `contains`, and verification report
status/failures) and returns the standard scenario result envelope (`passed = 1` iff matched).

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_all_spec_scenarios(wasm: bytes, req_tlv: bytes) -> bytes`

Executes an entire hydrated `.trn.v.md` scenario batch (raw `cli/spec/hydrate` scenarios TLV plus
optional auto-generated zero-arg `() -> bool` `## Tests` calls), resolving `@file(...)` fixtures
against confined read-only `fix0/`..`fixN/` mounts via `std/fs/file`, dispatching all 8 scenario
kinds (`TypedCall`, `Property`, `StateMachine`, `Simulate`, `Topology`, `Sequence`,
`AlgebraicProperty`, `Stateful`), and returning a single merged scenario result envelope.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`
