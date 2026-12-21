# compiler/spec_verify

Self-hosted `.trn.v.md` verification analysis pass: parses canonical `#### Fuzz` headings and single-backtick relational/boolean rules, generates deterministic corpus + mutated fuzz batches (`XorShift64`), synthesizes valid extremal boundary corners from `Given` (`requires`) contracts, and validates/overlays spec-authoritative `(req ...)` / `(ens ...)` contracts directly on S-expression module ASTs.

## Limits
- Wasm size: <= 68 KB

## Behavior

### `parse_property_heading(heading: bytes, consts_tlv: bytes) -> bytes`

Parses a canonical `Fuzz (<N> runs, \`v\`: kind(lo..=hi), ...)` heading with constant substitution into a compact TLV descriptor (`[0, 1, u32 seeds, u32 var_count, ...]`) or an error payload (`[1, msg...]`).

- Returns `len(result) >= 1`

| heading | consts_tlv | returns |
| --- | --- | --- |
| "Fuzz (5 runs, `n`: int(0..=24))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x01\x00n\x01\x00\x00\x00\x00\x00\x00\x00\x00\x18\x00\x00\x00\x00\x00\x00\x00" |
| "Fuzz (5 runs, `s`: ascii(0..=8))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x01\x00s\x03\x00\x00\x00\x00\x08\x00\x00\x00" |
| "Fuzz (5 runs, `b`: bytes(0..=16))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x01\x00b\x02\x00\x00\x00\x00\x10\x00\x00\x00" |
| "Fuzz (5 runs, `xs`: buf(0..=8, -5..=5))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x02\x00xs\x04\x00\x00\x00\x00\x08\x00\x00\x00\xfb\xff\xff\xff\xff\xff\xff\xff\x05\x00\x00\x00\x00\x00\x00\x00" |
| "Property (10 runs, `n`: int(0..=24))" | b"\x00\x00\x00\x00" | b"\x01Fuzz heading must start with 'Fuzz (<N> runs, ...)'" |
| "Fuzz (5 runs, `n` in `0..=24`)" | b"\x00\x00\x00\x00" | b"\x01variable generator must use '`<var>`: int|bytes|ascii|text|buf|list(<lo>..=<hi>)'" |
| "Fuzz (5 runs, `s`: ascii len `0..=8`)" | b"\x00\x00\x00\x00" | b"\x01variable generator must use '`<var>`: int|bytes|ascii|text|buf|list(<lo>..=<hi>)'" |
| "Fuzz (1 runs, `n`: int(7..=7))" | b"\x00\x00\x00\x00" | b"\x00\x01\x01\x00\x00\x00\x01\x00\x00\x00\x01\x00n\x01\x07\x00\x00\x00\x00\x00\x00\x00\x07\x00\x00\x00\x00\x00\x00\x00" |
| "Fuzz (1 runs, `n`: int(6..=8))" | b"\x00\x00\x00\x00" | b"\x01Fuzz with 1 run requires equal endpoints (use >= 2 runs)" |

### `split_property_bullet(bullet: bytes) -> bytes`

Splits a canonical single-backtick `Fuzz` rule bullet `` `<expr>` `` on its unique top-level relational operator (`==`, `!=`, `<`, `<=`, `>`, `>=`, or `op_tag = 7` for boolean predicates), returning `[0, op_tag, u32 lhs_s, u32 lhs_e, u32 rhs_s, u32 rhs_e]` or `[1, msg...]`.

- Returns `len(result) >= 1`

| bullet | returns |
| --- | --- |
| "`f(x) >= x + 1`" | b"\x00\x06\x01\x00\x00\x00\x06\x00\x00\x00\x08\x00\x00\x00\x0e\x00\x00\x00" |
| "`is_ok(x)`" | b"\x00\x07\x01\x00\x00\x00\x09\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" |
| "`f(x)` == `x + 1`" | b"\x01Fuzz rule must be wrapped in single backticks '`<expr>`'" |

### `generate_fuzz_batch(vars_tlv: bytes, seeds: int, base_seed: int) -> bytes`

Generates `seeds` deterministic boundary-first + corpus-mutated typed fuzz inputs using `XorShift64`, returning `[0, u32 run_count, ...]` or `[1, msg...]`.

- Given `0 <= seeds <= 100000`
- Returns `len(result) >= 1`

| vars_tlv | seeds | base_seed | returns |
| --- | --- | --- | --- |
| b"\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00" | 2 | 1 | b"\x00\x02\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x01\x0a\x00\x00\x00\x00\x00\x00\x00" |
| b"\x01\x00\x00\x00\x01\x0a\x00\x00\x00\x00\x00\x00\x00\x05\x00\x00\x00\x00\x00\x00\x00" | 2 | 1 | b"\x01empty integer range" |

### `synthesize_extremal_corners(params_tlv: bytes, req_src: bytes, req_ast: buf) -> bytes`

Extracts finite `[lo, hi]` scalar and buffer-length domains from `req_src`/`req_ast`, runs transitive relational propagation, combines up to 16 extremal corner tuples, filters by checked predicate evaluation, and returns `[0, u32 corner_count, i64 vals...]`.

- Returns `len(result) >= 5`

### `overlay_spec_contracts(mod_src: bytes, mod_ast: buf, exports_tlv: bytes) -> bytes`

Validates all spec-declared export signatures against `mod_ast` (duplicate exports, missing functions, arity, reserved `result` parameter names, param & return types) and rewrites `mod_src` with spec-authoritative `(req ...)` / `(ens ...)` clauses using capture-avoiding parameter renaming and byte-safe Core §6.3 string predicate desugaring (`is_empty`, `starts_with`, `ends_with`, `contains`, `is_ascii`, `is_ascii_printable`, `is_ascii_alphanumeric`, `has_control_chars`).

- Returns `len(result) >= 1`

### `overlay_spec_contracts_with_invs(mod_src: bytes, mod_ast: buf, exports_tlv: bytes, invs_tlv: bytes) -> bytes`

Performs full spec-authoritative contract overlay for exported functions, injects matching struct `## Invariants` from `invs_tlv` (including transitively nested struct-typed fields inside wrapper structs up to depth 8) onto non-exported internal functions (preserving their existing `(req ...)` / `(ens ...)` clauses), and automatically injects `(inv ...)` loop invariants onto `(while ...)` and `(loop ...)` blocks for live struct variables whose types (or nested struct-typed fields) declare `## Invariants` and that are mutated inside the loop via `mut` calls or struct-returning `(set ...)` reassignments.

- Returns `len(result) >= 1`

### `expand_spec_invariants(mod_src: bytes, mod_ast: buf, invs_tlv: bytes, exports_tlv: bytes) -> bytes`

Validates every module-level `## Invariants` struct target against `mod_ast` and expands matching struct invariants (capture-avoiding over `(forall ...)`, `(get ...)`, `(is ...)`, and `(call ...)`, and recursively expanding invariants for struct-typed fields nested inside wrapper structs via `(get <target> <field>)` up to depth 8) into preconditions on matching parameters and postconditions on matching `mut` parameters and return values, returning `[0, expanded_exports_tlv...]` or `[1, u32 err_count, (u32-str msg)...]`.

- Returns `len(result) >= 1`

### `check_spec_constants(mod_src: bytes, mod_ast: buf, spec_consts_tlv: bytes) -> bytes`

Verifies that every top-level `(const NAME ...)` in `mod_ast` whose name also appears in `spec_consts_tlv` (encoded `[u32 count]([u32 name_len][name][TypedVal])*`) matches the spec-declared `## Constants` value, returning `[0]` on success or `[1, msg...]` on contradiction.

- Returns `len(result) >= 1`
