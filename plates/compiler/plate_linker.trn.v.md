# compiler/plate_linker

Composes monotonic `_plate.trn.v.md` capability and budget ceilings, verifies module capability boundaries, detects Plate include cycles, performs capability-attenuated call-graph tree-shaking, filters Wasm export sections, collects module call-graph callees, rewrites dependency IR modules for cross-plate linking, validates `.trn.v.md` constants & `### Case` bullets, performs capture-avoiding S-expression constant substitution, and verifies Mermaid `## Topology` flowcharts and `### State Machine` verification plans.

## Constants
- `CAP_NONE_ONLY = 66977793`
- `CAP_ALLOC_ONLY = 66846723`
- `CAP_ALLOC_RNG_ONLY = 65798163`
- `SMT_INT_EXPLICIT = 34359738368`
- `SMT_CHECKED_EXPLICIT = 42949672960`
- `SMT_BV64_EXPLICIT = 51539607552`
- `STATUS_OK = 0`
- `ERR_CAP_ATTENUATION = 1`
- `ERR_INVALID_EDGE = 2`

## Limits
- Wasm size: <= 52 KB
- Memory: <= 256 KB

## Behavior

### `check_module_caps(cap_flags: int, module_eff_mask: int) -> int`

Computes the bitmask of forbidden effects used by a module (`0` if all used effects are allowed by `cap_flags`).

- Given `cap_flags >= 0`
- Given `0 <= module_eff_mask <= 65535`
- Returns `0 <= result <= 65535`

| cap_flags | module_eff_mask | returns |
| --- | --- | --- |
| 0 | 15 | 0 |
| CAP_NONE_ONLY | 0 | 0 |
| CAP_NONE_ONLY | 1 | 1 |
| CAP_ALLOC_ONLY | 1 | 0 |
| CAP_ALLOC_ONLY | 3 | 2 |
| CAP_ALLOC_RNG_ONLY | 9 | 0 |
| CAP_ALLOC_RNG_ONLY | 11 | 2 |

### `read_sbuf_complexity(hdr: buf) -> buf`

Reads the optional `REC_COMPLEXITY` (`kind = 40`) record from a `spec_parser` buffer `hdr`, returning a 5-word buffer `[max_fn_params, max_fn_branches, max_loop_depth, max_fn_lines, max_file_lines]` with `-1` for unset fields.

- Given `len(hdr) >= 16`
- Returns `len(result) == 5`

| hdr | returns |
| --- | --- |
| [0, 0, 0, 0, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [-1, -1, -1, -1, -1] |
| [0, 0, 0, 0, 0, -1, -1, -1, 1, 0, 0, 0, 0, 0, 0, 0, 40, 12, 40, 3, -1, 800] | [12, 40, 3, -1, 800] |

### `apply_policy_ceiling(policy_hdr: buf, child_hdr: buf) -> buf`

Monotonically intersects a parent `_plate.trn.v.md` capability, resource budget, SMT overflow mode, and structural complexity (`REC_COMPLEXITY = 40`, defaults `8 / 30 / 3 / 150 / 600`) ceiling onto a child spec header (`len >= 16`, optionally carrying records at `[16..]`), returning a 13-word result `[v_mask, v_cnt, eff_flags, eff_wasm, eff_arena, eff_fuel, bad_caps, bad_budgets, eff_params, eff_branches, eff_loop_depth, eff_fn_lines, eff_file_lines]`.

- Given `len(policy_hdr) >= 16`
- Given `len(child_hdr) >= 16`
- Returns `len(result) == 13`

| policy_hdr | child_hdr | returns |
| --- | --- | --- |
| [0, 0, 0, 0, CAP_ALLOC_ONLY, 4096, 65536, 10000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, CAP_NONE_ONLY, 2048, 0, 5000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, CAP_NONE_ONLY, 2048, 0, 5000, 0, 0, -1, -1, -1, -1, -1] |
| [0, 0, 0, 0, CAP_ALLOC_ONLY, 2048, 65536, 5000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, CAP_ALLOC_RNG_ONLY, 8192, 131072, 20000, 0, 0, 0, 0, 0, 0, 0, 0] | [29, 4, CAP_ALLOC_ONLY, 2048, 65536, 5000, 8, 7, -1, -1, -1, -1, -1] |
| [0, 0, 0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0, -1, -1, -1, -1, -1] |
| [0, 0, 0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, SMT_INT_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [32, 1, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 8, -1, -1, -1, -1, -1] |
| [0, 0, 0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, SMT_BV64_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [32, 1, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 8, -1, -1, -1, -1, -1] |
| [0, 0, 0, 0, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, SMT_BV64_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, SMT_BV64_EXPLICIT, -1, -1, -1, 0, 0, -1, -1, -1, -1, -1] |
| [0, 0, 0, 0, 0, -1, -1, -1, 1, 0, 0, 0, 0, 0, 0, 0, 40, 12, 40, 3, 200, 800] | [0, 0, 0, 0, 0, -1, -1, -1, 1, 0, 0, 0, 0, 0, 0, 0, 40, 6, -1, 2, -1, 500] | [0, 0, 0, -1, -1, -1, 0, 0, 6, 40, 2, 200, 500] |
| [0, 0, 0, 0, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, 0, -1, -1, -1, 1, 0, 0, 0, 0, 0, 0, 0, 40, 12, 50, 4, 200, 900] | [64, 5, 0, -1, -1, -1, 0, 496, 8, 30, 3, 150, 600] |

### `detect_plate_cycle(node_count: int, edges: buf) -> int`

Runs cycle detection over a directed Plate include graph, returning `1` if a cycle exists and `0` if acyclic.

- Given `0 <= node_count <= 256`
- Returns `0 <= result <= 1`

| node_count | edges | returns |
| --- | --- | --- |
| 0 | [] | 0 |
| 3 | [0, 1, 1, 2] | 0 |
| 4 | [0, 1, 0, 2, 1, 3, 2, 3] | 0 |
| 2 | [0, 1, 1, 0] | 1 |
| 3 | [0, 1, 1, 2, 2, 0] | 1 |
| 2 | [1, 1] | 1 |

### `tree_shake_graph(fn_count: int, local_count: int, fn_effs: buf, edges: buf) -> buf`

Computes the minimal reachable function set from `0..local_count` while enforcing capability attenuation masks along every call edge.

- Given `0 <= local_count <= fn_count`
- Given `fn_count <= 256`
- Given `len(fn_effs) >= fn_count`
- Returns `len(result) == 4 + fn_count * 2`

| fn_count | local_count | fn_effs | edges | returns |
| --- | --- | --- | --- | --- |
| 4 | 1 | [0, 0, 1, 0] | [0, 1, 0, 2, 3, -1] | [STATUS_OK, 1, -1, 0, 1, 1, 0, 0, 65535, 0, 65535, 65535] |
| 3 | 1 | [0, 0, 1] | [0, 1, 0, 1, 2, -1] | [ERR_CAP_ATTENUATION, 2, 2, 1, 1, 1, 1, 65535, 0, 0] |
| 3 | 1 | [1, 0, 1] | [0, 1, 1, 1, 2, -1] | [STATUS_OK, 2, -1, 0, 1, 1, 1, 65535, 1, 1] |

### `filter_wasm_exports(wasm: bytes, allow_names: bytes) -> bytes`

Filters Section 7 (Export Section) of a WebAssembly 1.0 binary so only non-function exports (`memory`, `__arena_ptr`, etc.) and function exports (`kind == 0`) matching a ULEB32 length-prefixed entry (`[uleb32(len)][utf8 bytes]...`) in `allow_names` remain. Returns empty `bytes` if the input header, sections, duplicate Section 7, export kind (`> 3`), allowlist framing, or LEB128 integers are malformed.

- Returns `len(result) <= len(wasm) + 16`

| wasm | allow_names | returns |
| --- | --- | --- |
| "" | "" | "" |
| "bad" | "\x01f" | "" |
| "\0asm\x01\0\0\0" | "" | "\0asm\x01\0\0\0" |
| "\0asm\x01\0\0\0\x07\x01\0\x07\x01\0" | "" | "" |

### `collect_module_callees(src: bytes, ast: buf) -> bytes`

Scans a parsed `.trn` module AST (`sexpr_lexer` -> `sexpr_parser`) and returns newline-delimited `fn_name\tcallee_name\n` edges for every `(call <callee> ...)` inside each `(fn ...)` definition (contracts, invariants, termination measures, and body). Returns empty `bytes` if `ast` is malformed or empty.

- Returns `len(result) >= 0`

| src | ast | returns |
| --- | --- | --- |
| "" | [] | "" |
| "(module m)" | [1, 0, 0, 0] | "" |

### `rewrite_dep_module(src: bytes, ast: buf, ns: bytes) -> bytes`

Rewrites a parsed dependency `.trn` module for cross-plate linking under namespace `ns`: mangles local `struct`/`enum` names (`Dep_<ns>__<Name>`), qualified `dep::Type` / `dep::CONST` references, qualifies intra-module `(call ...)` targets with `<ns>::`, and inlines module `(const ...)` literals while respecting lexical shadowing (`params`, `result` in `ens`, `let`/`let_mut`/`join`, `match` bindings, and `forall` binders). Returns empty `bytes` if `ast` is malformed or output exceeds bounds.

- Returns `len(result) >= 0`

| src | ast | ns | returns |
| --- | --- | --- | --- |
| "" | [] | "a/b" | "" |
| "(module m)" | [1, 0, 0, 0] | "a/b" | "" |

### `expand_module_uses(src: bytes, ast: buf) -> bytes`

Expands top-level `(use <target_ns> as <alias>)` module aliases inside a parsed `(module ...)` AST, stripping the `(use ...)` forms and rewriting every non-string `<alias>::<member>` atom into `<target_ns>::<member>`. Returns `src` verbatim when no `(use ...)` forms are present, or empty `bytes` if `ast` or any `(use ...)` declaration is malformed, duplicate, or overflows output bounds.

- Returns `len(result) >= 0`

| src | ast | returns |
| --- | --- | --- |
| "" | [] | "" |
| "(module m)" | [1, 0, 0, 0] | "" |

### `validate_const_name(name: bytes) -> int`

Validates a `.trn.v.md` `## Constants` identifier. Returns `0` when valid and non-reserved, `1` when not a valid identifier (`[A-Za-z_][A-Za-z0-9_]*`), and `2` when ASCII-case-insensitively matching a reserved keyword (`true`, `false`, `unit`, `result`, `returns`, `stdout`, `seed`).

- Returns `0 <= result <= 2`

| name | returns |
| --- | --- |
| "MAX_LEN" | 0 |
| "_k0" | 0 |
| "" | 1 |
| "9bad" | 1 |
| "a-b" | 1 |
| "true" | 2 |
| "RESULT" | 2 |
| "Seed" | 2 |

### `parse_case_bullet(bullet: bytes, param_names: bytes) -> bytes`

Parses a `### Case` bullet `- <field>: <value>` against newline-delimited `param_names`. Returns `[0x01][target_tag:u8][param_idx:u16_le][trimmed_value_bytes]` (where `target_tag` is `0=Seed`, `1=Returns`, `2=Stdout`, `3=Param`, `4=Stdin`, `5=Stderr`, `6=ReturnsField`, `7=AfterParam`), or `[0x00]<utf8 error>` on missing colon or unknown field.

- Returns `len(result) > 0`

| bullet | param_names | returns |
| --- | --- | --- |
| "`x`: 42" | "x\ny" | b"\x01\x03\x00\x0042" |
| "y: \"hi\"" | "x\ny" | b"\x01\x03\x01\x00\"hi\"" |
| "returns: 7" | "x\ny" | b"\x01\x01\x00\x007" |
| "stdout: " | "x" | b"\x01\x02\x00\x00" |
| "stdin: \"\"" | "x" | b"\x01\x04\x00\x00\"\"" |
| "stderr: \"\"" | "x" | b"\x01\x05\x00\x00\"\"" |
| "returns.ok: true" | "x" | b"\x01\x06\x00\x00true" |
| "after x.count: 2" | "x\ny" | b"\x01\x07\x00\x002" |
| "after ghost: 1" | "x" | b"\x00unknown field 'after ghost' in '### Case'" |
| "seed: 99" | "x" | b"\x01\x00\x00\x0099" |
| "seed: 99" | "seed" | b"\x01\x03\x00\x0099" |
| "no_colon" | "x" | b"\x00'### Case' bullet must use '- <field>: <value>' syntax" |
| "bogus: 1" | "x" | b"\x00unknown field 'bogus' in '### Case'" |

### `substitute_sexpr_consts(expr_src: bytes, consts_tlv: bytes, shadowed_tlv: bytes) -> bytes`

Performs capture-avoiding `## Constants` substitution on a canonical Terrane S-expression. `consts_tlv` encodes `[u32_le name_len][name][u32_le repl_len][repl]...` and `shadowed_tlv` encodes `[u32_le name_len][name]...`. Preserves list heads, string literals, `call`/`new`/`host`/`make`/`get`/`is` non-value slots, and lexical shadowing introduced by `(forall <var> <lo> <hi> <body>)`.

- Returns `len(result) >= 0`

| expr_src | consts_tlv | shadowed_tlv | returns |
| --- | --- | --- | --- |
| "(add x MAX)" | b"\x03\x00\x00\x00MAX\x02\x00\x00\x0010" | b"\x01\x00\x00\x00x" | "(add x 10)" |
| "(forall MAX 0 MAX (lt MAX 5))" | b"\x03\x00\x00\x00MAX\x02\x00\x00\x0010" | "" | "(forall MAX 0 10 (lt MAX 5))" |
| "(get r MAX)" | b"\x03\x00\x00\x00MAX\x02\x00\x00\x0010" | "" | "(get r MAX)" |
| "(call MAX MAX)" | b"\x03\x00\x00\x00MAX\x02\x00\x00\x0010" | "" | "(call MAX 10)" |

### `verify_topology_edges(input: bytes) -> bytes`

Verifies a closed-world Mermaid `flowchart` (`## Topology`) against spec capability permissions, declared `## Dependencies`, and acyclicity (using `check_module_caps` and `detect_plate_cycle`). Returns `[u32_le err_count]` followed by `[u32_le msg_len][utf8 msg]` error records (`0` errors indicates success).

- Returns `len(result) >= 4`

| input | returns |
| --- | --- |
| b"\x00\x00\x00\x00\x00\x00\x00\x00\x03\x00\x00\x00app\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x00\x00\x00\x00" |

### `plan_fsm_verification(input: bytes) -> bytes`

Validates a Mermaid `stateDiagram-v2` specification against a module's enum definitions and transition function signature (2 unit-enum params, diagram state/event names, and `IntCode`/`DirectState`/`TaggedResult` return mode) and returns either `[0x00][u32_le err_count][len+msg...]` or `[0x01][state_enum_idx:u32][event_enum_idx:u32][ret_mode:u8][acc_len+acc][has_rej][rej_len+rej][cell_count:u32][cells...]`.

- Returns `len(result) > 0`

| input | returns |
| --- | --- |
| "" | b"\x00\x01\x00\x00\x00\x14\x00\x00\x00malformed FSM input!" |
