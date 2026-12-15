# compiler/orchestrator

End-to-end verification, WIT export, and compilation orchestrator composing the seven compiler passes (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, and `plate_linker`) to check specs, enforce budgets and capabilities, emit `.wit` worlds, and format JSON verdicts.

## Permissions
- Only: `alloc`

## Constants
- `STATUS_OK = 0`
- `STATUS_FAIL = 1`
- `GATE_SPEC_POLICY = 1`
- `GATE_CHECK = 2`
- `GATE_CAPS = 4`
- `GATE_EXPORTS = 8`
- `GATE_PROOF = 16`
- `GATE_WASM_BUDGET = 32`
- `GATE_FUEL_BUDGET = 64`
- `GATE_ARENA_BUDGET = 128`
- `CAP_NONE_ONLY = 130561`
- `CAP_ALLOC_ONLY = 130051`

## Limits
- Wasm size: <= 12 KB
- Memory: <= 128 KB
- Fuel: <= 10,000

## Functions

### `map_checker_eff_mask(checker_mask: int) -> int`

Translates an `ir_checker` effect bitmask (`io|clock|rng|alloc|async|fs|http|db`) into the canonical `spec_parser` / `plate_linker` bit layout (`alloc|io|clock|rng|async|fs|http|db`).

#### Contracts
- Given `0 <= checker_mask <= 255`
- Returns `0 <= result <= 255`

#### Examples
| checker_mask | returns |
| --- | --- |
| 0 | 0 |
| 1 | 2 |
| 2 | 4 |
| 4 | 8 |
| 8 | 1 |
| 16 | 16 |
| 32 | 32 |
| 64 | 64 |
| 128 | 128 |
| 9 | 3 |
| 15 | 15 |
| 31 | 31 |
| 63 | 63 |
| 255 | 255 |

#### Fuzz (32 runs, `m` in `0..=255`)
- `map_checker_eff_mask(m)` == `(m / 8) % 2 + (m % 2) * 2 + ((m / 2) % 2) * 4 + ((m / 4) % 2) * 8 + ((m / 16) % 2) * 16 + ((m / 32) % 2) * 32 + ((m / 64) % 2) * 64 + ((m / 128) % 2) * 128`

### `verify_exports(spec_src: bytes, spec_buf: buf, mod_src: bytes, ast: buf) -> buf`

Matches every exported function signature declared in `spec_buf` against the parsed module AST, checking names, parameter arities, parameter types, and return types.

#### Contracts
- Given `len(spec_buf) >= 16`
- Given `len(ast) >= 4`
- Returns `len(result) == 6`

#### Examples
| spec_src | spec_buf | mod_src | ast | returns |
| --- | --- | --- | --- | --- |
| "# a\n" | [0, 0, 2, 3, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | "(module a)" | [0, 0, -1, 0] | [STATUS_OK, 0, 0, 0, 0, 0] |
| "# a\n## `foo(x: int) -> int`\n" | [0, 0, 2, 3, 0, -1, -1, -1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 8, 11, 23, 26, 1] | "(module a)" | [0, 0, -1, 0] | [STATUS_FAIL, 0, 1, 0, 0, 0] |

### `evaluate_pipeline_verdict(policy_res: buf, chk_hdr: buf, exp_res: buf, proof_proved: int, proof_total: int, wasm_bytes: int, peak_fuel: int, peak_arena: int) -> buf`

Aggregates all 8 verification gates (spec/policy, IR check, capabilities, exports, Z3 proofs, Wasm size, fuel, and arena memory) into an 8-word verdict buffer.

#### Contracts
- Given `len(policy_res) >= 8`
- Given `len(chk_hdr) >= 6`
- Given `len(exp_res) >= 6`
- Given `proof_proved >= 0`
- Given `proof_total >= 0`
- Given `wasm_bytes >= 0`
- Given `peak_fuel >= 0`
- Given `peak_arena >= 0`
- Returns `len(result) == 8`

#### Examples
| policy_res | chk_hdr | exp_res | proof_proved | proof_total | wasm_bytes | peak_fuel | peak_arena | returns |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [0, 0, CAP_ALLOC_ONLY, 2048, 4096, 10000, 0, 0] | [0, 2, 0, 0, 8, 4] | [0, 2, 0, 0, 0, 0] | 6 | 6 | 512 | 300 | 64 | [1, 0, 0, 0, 0, 0, 0, 0] |
| [0, 0, CAP_ALLOC_ONLY, 2048, 4096, 10000, 0, 0] | [0, 1, 0, 0, 9, 2] | [0, 1, 0, 0, 0, 0] | 2 | 2 | 512 | 300 | 64 | [0, 4, 2, 0, 0, 0, 0, 0] |
| [0, 0, CAP_NONE_ONLY, 1024, 0, 500, 0, 0] | [0, 1, 0, 0, 0, 2] | [0, 1, 0, 0, 0, 0] | 2 | 3 | 2048 | 200 | 0 | [0, 48, 0, 0, 0, 0, 1024, 0] |
| [1, 2, CAP_NONE_ONLY, 1024, 0, 500, 0, 0] | [0, 1, 0, 0, 0, 1] | [1, 0, 1, 0, 0, 0] | 1 | 1 | 256 | 100 | 0 | [0, 9, 0, 2, 1, 0, 0, 0] |

### `format_verdict_json(verdict: buf, proved: int, total: int, wasm_bytes: int) -> bytes`

Formats the 8-word orchestrator verdict buffer into a compact, machine-readable UTF-8 JSON report.

#### Contracts
- Given `len(verdict) >= 8`
- Given `proved >= 0`
- Given `total >= 0`
- Given `wasm_bytes >= 0`
- Returns `len(result) > 0`

#### Examples
| verdict | proved | total | wasm_bytes | returns |
| --- | --- | --- | --- | --- |
| [1, 0, 0, 0, 0, 0, 0, 0] | 6 | 6 | 145 | "{\"passed\":true,\"fail_mask\":0,\"proved\":6,\"total\":6,\"wasm_bytes\":145,\"disallowed_caps\":0}" |
| [0, 20, 2, 0, 0, 0, 0, 0] | 2 | 3 | 512 | "{\"passed\":false,\"fail_mask\":20,\"proved\":2,\"total\":3,\"wasm_bytes\":512,\"disallowed_caps\":2}" |

### `emit_wit(spec_src: bytes, spec_buf: buf) -> bytes`

Formats a parsed `.trn.md` specification (`spec_src`, `spec_buf` from `spec_parser.wasm`) into a WebAssembly Component Model `.wit` package and world definition with `///` doc comments, capability imports, and exported function signatures.

#### Contracts
- Given `len(spec_buf) >= 16`
- Returns `len(result) > 0`

#### Examples
| spec_src | spec_buf | returns |
| --- | --- | --- |
| "# a\n" | [0, 0, 2, 3, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | "package terrane:a@0.1.0;\n\nworld a {\n}\n" |
| "# math/ring_math\n" | [0, 0, 2, 16, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | "package math:ring-math@0.1.0;\n\nworld ring-math {\n}\n" |
