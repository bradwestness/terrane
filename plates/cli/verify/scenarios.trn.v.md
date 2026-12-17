# cli/verify/scenarios

Self-hosted verification scenario runners (extremal budget stress, Mermaid `flowchart` topology,
Mermaid `stateDiagram-v2` FSM grids, algebraic/round-trip properties, and multi-seed chaos
simulations) executing target Wasm modules via `(host wasm.exec ...)` protocol v2.

## Permissions
- Only: `alloc, wasm`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)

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
