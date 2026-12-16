# cli/bootstrap/driver

Self-hosted 3-stage, 2-tier fixed-point compiler bootstrap orchestrator for `terrane bootstrap [--check]`.
Compiles the 5 core IR/codegen passes with embedded seeds (Round 1), compiles all 12 compiler passes
with Stage-1 (Round 2), verifies bit-exact `Stage 2 == Stage 3` convergence (Round 3), optionally
compiles and export-filters `plates/cli` with the fresh Stage-3 compiler passes, and either verifies
bit-exact equality against embedded `seed/*.wasm` files (`check_only`) or writes verified seeds to `out/`.

## Dependencies
- `std` (allow: `alloc, fs`)
- `cli/plate` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `pass_name(idx: int) -> bytes`

Returns the canonical module stem of compiler bootstrap pass `idx` (`0..=11`), or empty bytes if out of range.

- Returns `len(result) <= 16`

| idx | returns |
| --- | --- |
| 0 | "sexpr_lexer" |
| 1 | "sexpr_parser" |
| 2 | "ir_checker" |
| 3 | "smt_vcgen" |
| 4 | "wasm_emit" |
| 5 | "spec_parser" |
| 6 | "plate_linker" |
| 7 | "orchestrator" |
| 8 | "doc_emit" |
| 9 | "spec_values" |
| 10 | "spec_verify" |
| 11 | "ir_opt" |
| -1 | "" |
| 12 | "" |

### `run_bootstrap(check_only: bool, bootstrap_cli: bool, has_r0: bool, out_label: bytes) -> bytes`

Runs the complete 3-stage fixed-point bootstrap over mounted `compiler/`, `seed/`, `out/`, and optional `r0/` directories via `(host wasm.exec ...)` and `std/fs/file`. Returns `[0][utf8 summary]` on success or `[1][utf8 error]` on failure.

- Given `len(out_label) <= 2048`
- Returns `len(result) >= 1`

| check_only | bootstrap_cli | has_r0 | out_label | returns |
| --- | --- | --- | --- | --- |
| true | false | false | "out" | b"\x01failed to load compiler pass 'compiler/sexpr_lexer.trn'" |
