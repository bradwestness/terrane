# cli/oracle/grammar

Canonical grammar exporter for grammar-constrained decoding (`llama.cpp` GBNF, `XGrammar` /
`llguidance` / `Outlines` W3C EBNF) covering both Terrane's canonical SSA/ANF `.trn` IR and
VerifiedMark `0.5` `.trn.v.md` specifications.

## Constants
- `FMT_GBNF = 0`
- `FMT_EBNF = 1`
- `TARGET_TRN = 0`
- `TARGET_SPEC = 1`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `emit_trn_gbnf() -> bytes`

Returns the canonical GBNF grammar for Terrane `.trn` modules (`root ::= ws module ws`).

- Returns `len(result) >= 512`

### `emit_trn_ebnf() -> bytes`

Returns the canonical W3C/ISO EBNF grammar for Terrane `.trn` modules.

- Returns `len(result) >= 512`

### `emit_spec_gbnf() -> bytes`

Returns the canonical GBNF grammar for VerifiedMark `0.5` `.trn.v.md` specifications.

- Returns `len(result) >= 256`

### `emit_spec_ebnf() -> bytes`

Returns the canonical W3C/ISO EBNF grammar for VerifiedMark `0.5` `.trn.v.md` specifications.

- Returns `len(result) >= 256`

### `emit_grammar(fmt_id: int, target_id: int) -> bytes`

Returns the canonical grammar text for `(fmt_id, target_id)` where `fmt_id` is `FMT_GBNF` (`0`) or
`FMT_EBNF` (`1`) and `target_id` is `TARGET_TRN` (`0`) or `TARGET_SPEC` (`1`), or empty bytes for
invalid IDs.

- Returns `len(result) >= 0`
- When `fmt_id < 0 or fmt_id > 1 or target_id < 0 or target_id > 1`, returns `len(result) == 0`
- When `fmt_id == 0 and target_id == 0`, returns `len(result) >= 512`
- When `fmt_id == 1 and target_id == 0`, returns `len(result) >= 512`
- When `fmt_id == 0 and target_id == 1`, returns `len(result) >= 256`
- When `fmt_id == 1 and target_id == 1`, returns `len(result) >= 256`
