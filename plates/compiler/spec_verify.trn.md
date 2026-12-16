# compiler/spec_verify

Self-hosted `.trn.md` verification analysis pass: parses `#### Fuzz` / `#### Property` headings and relational bullets, generates deterministic corpus + mutated fuzz batches (`XorShift64`), synthesizes valid extremal boundary corners from `Given` (`requires`) contracts, and validates/overlays spec-authoritative `(req ...)` / `(ens ...)` contracts directly on S-expression module ASTs.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 25,000

## Functions

### `parse_property_heading(heading: bytes, consts_tlv: bytes) -> bytes`

Parses a `Fuzz (...)` or `Property (...)` heading with constant substitution into a compact TLV descriptor (`[0, is_property, u32 seeds, u32 var_count, ...]`) or an error payload (`[1, msg...]`).

#### Contracts
- Returns `len(result) >= 1`

#### Examples
| heading | consts_tlv | returns |
| --- | --- | --- |
| "Fuzz (10 runs, `n` in `0..=24`)" | b"\x00\x00\x00\x00" | b"\x00\x00\x0a\x00\x00\x00\x01\x00\x00\x00\x01\x00n\x01\x00\x00\x00\x00\x00\x00\x00\x00\x18\x00\x00\x00\x00\x00\x00\x00" |
| "Property (5 runs, `s`: ascii len `0..=8`)" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x01\x00s\x03\x00\x00\x00\x00\x08\x00\x00\x00" |
| "Property (5 runs, `n`: int(0..=24))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x01\x00n\x01\x00\x00\x00\x00\x00\x00\x00\x00\x18\x00\x00\x00\x00\x00\x00\x00" |
| "Property (5 runs, `s`: ascii(0..=8))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x01\x00s\x03\x00\x00\x00\x00\x08\x00\x00\x00" |
| "Property (5 runs, `b`: bytes(0..=16))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x01\x00b\x02\x00\x00\x00\x00\x10\x00\x00\x00" |
| "Property (5 runs, `xs`: buf(0..=8, -5..=5))" | b"\x00\x00\x00\x00" | b"\x00\x01\x05\x00\x00\x00\x01\x00\x00\x00\x02\x00xs\x04\x00\x00\x00\x00\x08\x00\x00\x00\xfb\xff\xff\xff\xff\xff\xff\xff\x05\x00\x00\x00\x00\x00\x00\x00" |

### `split_property_bullet(bullet: bytes) -> bytes`

Splits a `Fuzz` / `Property` rule bullet on its top-level relational operator (`==`, `!=`, `<`, `<=`, `>`, `>=`), returning `[0, op_tag, u32 lhs_s, u32 lhs_e, u32 rhs_s, u32 rhs_e]` or `[1, msg...]`.

#### Contracts
- Returns `len(result) >= 1`

#### Examples
| bullet | returns |
| --- | --- |
| "`f(x)` == `x + 1`" | b"\x00\x01\x00\x00\x00\x00\x07\x00\x00\x00\x09\x00\x00\x00\x11\x00\x00\x00" |
| "`a(x)` >= `b(x)`" | b"\x00\x06\x00\x00\x00\x00\x07\x00\x00\x00\x09\x00\x00\x00\x10\x00\x00\x00" |
| "`f(x) >= x + 1`" | b"\x00\x06\x01\x00\x00\x00\x06\x00\x00\x00\x08\x00\x00\x00\x0e\x00\x00\x00" |
| "`is_ok(x)`" | b"\x00\x07\x01\x00\x00\x00\x09\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" |

### `generate_fuzz_batch(vars_tlv: bytes, seeds: int, base_seed: int) -> bytes`

Generates `seeds` deterministic boundary-first + corpus-mutated typed fuzz inputs using `XorShift64`, returning `[0, u32 run_count, ...]` or `[1, msg...]`.

#### Contracts
- Given `0 <= seeds <= 100000`
- Returns `len(result) >= 1`

#### Examples
| vars_tlv | seeds | base_seed | returns |
| --- | --- | --- | --- |
| b"\x01\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x0a\x00\x00\x00\x00\x00\x00\x00" | 2 | 1 | b"\x00\x02\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x01\x0a\x00\x00\x00\x00\x00\x00\x00" |

### `synthesize_extremal_corners(params_tlv: bytes, req_src: bytes, req_ast: buf) -> bytes`

Extracts finite `[lo, hi]` scalar and buffer-length domains from `req_src`/`req_ast`, runs transitive relational propagation, combines up to 16 extremal corner tuples, filters by checked predicate evaluation, and returns `[0, u32 corner_count, i64 vals...]`.

#### Contracts
- Returns `len(result) >= 5`

### `overlay_spec_contracts(mod_src: bytes, mod_ast: buf, exports_tlv: bytes) -> bytes`

Validates all spec-declared export signatures against `mod_ast` (duplicate exports, missing functions, arity, reserved `result` parameter names, param & return types) and rewrites `mod_src` with spec-authoritative `(req ...)` / `(ens ...)` clauses using capture-avoiding parameter renaming.

#### Contracts
- Returns `len(result) >= 1`
