# compiler/orchestrator

End-to-end verification, WIT export, algebraic property evaluation, and compilation orchestrator composing Terrane's self-hosted compiler passes to check specs, enforce budgets and capabilities, emit `.wit` worlds, evaluate resumable algebraic properties, and format JSON verdicts.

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
- `CAP_NONE_ONLY = 66977793`
- `CAP_ALLOC_ONLY = 66846723`

## Limits
- Wasm size: <= 44 KB
- Memory: <= 256 KB

## Behavior

### `map_checker_eff_mask(checker_mask: int) -> int`

Translates an `ir_checker` effect bitmask (`io|clock|rng|alloc|async|fs|http|db|net|smt|wasm`) into the canonical `spec_parser` / `plate_linker` 16-bit layout (`alloc|io|clock|rng|async|fs|http|db|net|smt|wasm`).

- Given `0 <= checker_mask <= 65535`
- Returns `0 <= result <= 65535`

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
| 256 | 256 |
| 9 | 3 |
| 15 | 15 |
| 31 | 31 |
| 63 | 63 |
| 511 | 511 |
| 512 | 512 |
| 1024 | 1024 |
| 2047 | 2047 |

#### Fuzz (32 runs, `m`: int(0..=2047))
- `map_checker_eff_mask(m) == (m / 8) % 2 + (m % 2) * 2 + ((m / 2) % 2) * 4 + ((m / 4) % 2) * 8 + (m / 16) * 16`

### `verify_exports(spec_src: bytes, spec_buf: buf, mod_src: bytes, ast: buf) -> buf`

Matches every exported function signature declared in `spec_buf` against the parsed module AST, checking names, parameter arities, parameter types, and return types.

- Given `len(spec_buf) >= 16`
- Given `len(ast) >= 4`
- Returns `len(result) == 6`

| spec_src | spec_buf | mod_src | ast | returns |
| --- | --- | --- | --- | --- |
| "# a\n" | [0, 0, 2, 3, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | "(module a)" | [0, 0, -1, 0] | [STATUS_OK, 0, 0, 0, 0, 0] |
| "# a\n## `foo(x: int) -> int`\n" | [0, 0, 2, 3, 0, -1, -1, -1, 1, 1, 0, 0, 0, 0, 0, 0, 1, 8, 11, 23, 26, 1] | "(module a)" | [0, 0, -1, 0] | [STATUS_FAIL, 0, 1, 0, 0, 0] |

### `evaluate_pipeline_verdict(policy_res: buf, chk_hdr: buf, exp_res: buf, proof_proved: int, proof_total: int, wasm_bytes: int, peak_fuel: int, peak_arena: int) -> buf`

Aggregates all 8 verification gates (spec/policy, IR check, capabilities, exports, Z3 proofs, Wasm size, fuel, and arena memory) into an 8-word verdict buffer.

- Given `len(policy_res) >= 8`
- Given `len(chk_hdr) >= 6`
- Given `len(exp_res) >= 6`
- Given `proof_proved >= 0`
- Given `proof_total >= 0`
- Given `wasm_bytes >= 0`
- Given `peak_fuel >= 0`
- Given `peak_arena >= 0`
- Returns `len(result) == 8`

| policy_res | chk_hdr | exp_res | proof_proved | proof_total | wasm_bytes | peak_fuel | peak_arena | returns |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [0, 0, CAP_ALLOC_ONLY, 2048, 4096, 10000, 0, 0] | [0, 2, 0, 0, 8, 4] | [0, 2, 0, 0, 0, 0] | 6 | 6 | 512 | 300 | 64 | [1, 0, 0, 0, 0, 0, 0, 0] |
| [0, 0, CAP_ALLOC_ONLY, 2048, 4096, 10000, 0, 0] | [0, 1, 0, 0, 9, 2] | [0, 1, 0, 0, 0, 0] | 2 | 2 | 512 | 300 | 64 | [0, 4, 2, 0, 0, 0, 0, 0] |
| [0, 0, CAP_NONE_ONLY, 1024, 0, 500, 0, 0] | [0, 1, 0, 0, 0, 2] | [0, 1, 0, 0, 0, 0] | 2 | 3 | 2048 | 200 | 0 | [0, 48, 0, 0, 0, 0, 1024, 0] |
| [1, 2, CAP_NONE_ONLY, 1024, 0, 500, 0, 0] | [0, 1, 0, 0, 0, 1] | [1, 0, 1, 0, 0, 0] | 1 | 1 | 256 | 100 | 0 | [0, 9, 0, 2, 1, 0, 0, 0] |

### `format_verdict_json(verdict: buf, proved: int, total: int, wasm_bytes: int) -> bytes`

Formats the 8-word orchestrator verdict buffer into a compact, machine-readable UTF-8 JSON report.

- Given `len(verdict) >= 8`
- Given `proved >= 0`
- Given `total >= 0`
- Given `wasm_bytes >= 0`
- Returns `len(result) > 0`

| verdict | proved | total | wasm_bytes | returns |
| --- | --- | --- | --- | --- |
| [1, 0, 0, 0, 0, 0, 0, 0] | 6 | 6 | 145 | "{\"passed\":true,\"fail_mask\":0,\"proved\":6,\"total\":6,\"wasm_bytes\":145,\"disallowed_caps\":0}" |
| [0, 20, 2, 0, 0, 0, 0, 0] | 2 | 3 | 512 | "{\"passed\":false,\"fail_mask\":20,\"proved\":2,\"total\":3,\"wasm_bytes\":512,\"disallowed_caps\":2}" |

### `emit_wit(spec_src: bytes, spec_buf: buf) -> bytes`

Formats a parsed `.trn.v.md` specification (`spec_src`, `spec_buf` from `spec_parser.wasm`) into a WebAssembly Component Model `.wit` package and world definition with `///` doc comments, capability imports, and exported function signatures.

- Given `len(spec_buf) >= 16`
- Returns `len(result) > 0`

| spec_src | spec_buf | returns |
| --- | --- | --- |
| "# a\n" | [0, 0, 2, 3, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | "package terrane:a@0.1.0;\n\nworld a {\n}\n" |
| "# math/ring_math\n" | [0, 0, 2, 16, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | "package math:ring-math@0.1.0;\n\nworld ring-math {\n}\n" |

### `lower_inline_expr(src: bytes) -> bytes`

Lexes and parses a `.trn.v.md` inline contract or property expression into a canonical Terrane prefix S-expression (supporting `implies`, `or`, `and`, chained ordering, equality, arithmetic, unary `not`/`-`, postfix `.field`, struct literals `Type { k: v }`, string literals `"..."`, `if c then a else b`, `len`, `tag`, `is [not]`, `old`, `forall`, and function calls). Returns a NUL-prefixed error message on invalid syntax.

- Returns `len(result) > 0`

| src | returns |
| --- | --- |
| "0 <= n <= 1024" | "(and (le 0 n) (le n 1024))" |
| "a + b * 2" | "(add a (mul b 2))" |
| "not flag and x != -5" | "(and (not flag) (ne x -5))" |
| "a implies b or c" | "(implies a (or b c))" |
| "if x > 0 then x else -x" | "(select (gt x 0) x (neg x))" |
| "len(buf) >= 1 and r.len == 4" | "(and (ge (len buf) 1) (eq (get r len) 4))" |
| "res is Ok and tag(res) == 0" | "(and (is res Ok) (eq (tag res) 0))" |
| "clamp(x, 0, 1_000)" | "(call clamp x 0 1000)" |
| "a.b.c" | "(get (get a b) c)" |
| "load(arr, i) >= 0" | "(ge (load arr i) 0)" |
| "load_u8(buf, i) == 65" | "(eq (load_u8 buf i) 65)" |
| "forall(i, 0, len(arr), load(arr, i) == 0)" | "(forall i 0 (len arr) (eq (load arr i) 0))" |
| "a between 0 and max and b between 0 and max" | "(and (and (le 0 a) (le a max)) (and (le 0 b) (le b max)))" |
| "state is Shipped implies result < 0" | "(implies (is state Shipped) (lt result 0))" |
| "state is not Shipped or not flag" | "(or (not (is state Shipped)) (not flag))" |
| "b.depth == old(b.depth) + 1" | "(eq (get b depth) (add (old (get b depth)) 1))" |
| "increment(Counter { value: v }, d).value" | "(get (call increment (struct Counter (value v)) d) value)" |
| "Point { x: 1, y: a + 2 }" | "(struct Point (x 1) (y (add a 2)))" |
| "(1 << result) == v" | "(eq (shl 1 result) v)" |
| "x & 1 == 0 and (x >> 1) >= 0" | "(and (eq (band x 1) 0) (ge (shr x 1) 0))" |
| "a implies b implies c" | "(implies a (implies b c))" |
| "a | b ^ c & d << 1" | "(bor a (bxor b (band c (shl d 1))))" |
| "starts_with(s, \"GET\")" | "(call starts_with s \"GET\")" |

### `eval_prop_step(expr_src: bytes, env_tlv: bytes, call_cache_tlv: bytes, meta_tlv: bytes) -> bytes`

Evaluates a canonical Terrane algebraic property S-expression against `env_tlv` (variable bindings), `call_cache_tlv` (completed left-to-right Wasm function call return values), and `meta_tlv` (declared module function names and enum variant/arity/tag metadata), including Core §6.3 built-in string predicates when not shadowed by a module export. Returns `[0x01]<TypedVal TLV>` when complete, `[0x02][callee_len:u32][callee][nargs:u32][arg_tlv...]` when a Wasm function call must be executed by the host, or `[0x00]<utf8 error>` on runtime/type/overflow error.

- Returns `len(result) > 0`

| expr_src | env_tlv | call_cache_tlv | meta_tlv | returns |
| --- | --- | --- | --- | --- |
| "(add 2 3)" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x01\x05\x00\x00\x00\x00\x00\x00\x00" |
| "(not false)" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x02\x01" |
| "(len \"abc\")" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x01\x03\x00\x00\x00\x00\x00\x00\x00" |
| "(call f 7)" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00" | b"\x01\x00\x00\x00\x01\x00\x00\x00f\x00\x00\x00\x00" | b"\x02\x01\x00\x00\x00f\x01\x00\x00\x00\x01\x07\x00\x00\x00\x00\x00\x00\x00" |
| "(call f 7)" | b"\x00\x00\x00\x00" | b"\x01\x00\x00\x00\x01\x09\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x00\x00\x00\x01\x00\x00\x00f\x00\x00\x00\x00" | b"\x01\x01\x09\x00\x00\x00\x00\x00\x00\x00" |
| "(get (struct Counter (value 42)) value)" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x01\x2a\x00\x00\x00\x00\x00\x00\x00" |
| "(shl 1 4)" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x01\x10\x00\x00\x00\x00\x00\x00\x00" |
| "(band 29 24)" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x01\x18\x00\x00\x00\x00\x00\x00\x00" |

### `compare_prop_vals(op_code: int, lhs_tlv: bytes, rhs_tlv: bytes, meta_tlv: bytes) -> int`

Compares two canonical `TypedVal` TLV values under `op_code` (`0=Eq`, `1=Ne`, `2=Lt`, `3=Le`, `4=Gt`, `5=Ge`), supporting structural `Bytes`/`Buf`/`Struct`/`Enum` equality, order-independent struct field matching, and `Bool`/`Enum`-tag vs `Int` matching via `meta_tlv`. Returns `1` if the relation holds, `0` otherwise.

- Given `0 <= op_code <= 5`
- Returns `0 <= result <= 1`

| op_code | lhs_tlv | rhs_tlv | meta_tlv | returns |
| --- | --- | --- | --- | --- |
| 0 | b"\x01\x05\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x05\x00\x00\x00\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | 1 |
| 2 | b"\x01\x03\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x05\x00\x00\x00\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | 1 |
| 2 | b"\x01\x05\x00\x00\x00\x00\x00\x00\x00" | b"\x01\x03\x00\x00\x00\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | 0 |
| 0 | b"\x04\x02\x00\x00\x00hi" | b"\x04\x02\x00\x00\x00hi" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | 1 |
| 1 | b"\x04\x02\x00\x00\x00hi" | b"\x04\x02\x00\x00\x00no" | b"\x00\x00\x00\x00\x00\x00\x00\x00" | 1 |
