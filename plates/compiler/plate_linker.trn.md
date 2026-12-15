# compiler/plate_linker

Composes monotonic `_policy.trn.md` capability and budget ceilings, verifies module capability boundaries, detects Plate include cycles, performs capability-attenuated call-graph tree-shaking, filters Wasm export sections, collects module call-graph callees, and rewrites dependency IR modules for cross-plate linking.

## Permissions
- Only: `alloc`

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
- Wasm size: <= 24 KB
- Memory: <= 128 KB
- Fuel: <= 25,000

## Functions

### `check_module_caps(cap_flags: int, module_eff_mask: int) -> int`

Computes the bitmask of forbidden effects used by a module (`0` if all used effects are allowed by `cap_flags`).

#### Contracts
- Given `cap_flags >= 0`
- Given `0 <= module_eff_mask <= 65535`
- Returns `0 <= result <= 65535`

#### Examples
| cap_flags | module_eff_mask | returns |
| --- | --- | --- |
| 0 | 15 | 0 |
| CAP_NONE_ONLY | 0 | 0 |
| CAP_NONE_ONLY | 1 | 1 |
| CAP_ALLOC_ONLY | 1 | 0 |
| CAP_ALLOC_ONLY | 3 | 2 |
| CAP_ALLOC_RNG_ONLY | 9 | 0 |
| CAP_ALLOC_RNG_ONLY | 11 | 2 |

### `apply_policy_ceiling(policy_hdr: buf, child_hdr: buf) -> buf`

Monotonically intersects a parent `_policy.trn.md` capability/budget ceiling onto a child spec header, reporting any violations.

#### Contracts
- Given `len(policy_hdr) >= 16`
- Given `len(child_hdr) >= 16`
- Returns `len(result) == 8`

#### Examples
| policy_hdr | child_hdr | returns |
| --- | --- | --- |
| [0, 0, 0, 0, CAP_ALLOC_ONLY, 4096, 65536, 10000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, CAP_NONE_ONLY, 2048, 0, 5000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, CAP_NONE_ONLY, 2048, 0, 5000, 0, 0] |
| [0, 0, 0, 0, CAP_ALLOC_ONLY, 2048, 65536, 5000, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, CAP_ALLOC_RNG_ONLY, 8192, 131072, 20000, 0, 0, 0, 0, 0, 0, 0, 0] | [29, 4, CAP_ALLOC_ONLY, 2048, 65536, 5000, 8, 7] |
| [0, 0, 0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0] |
| [0, 0, 0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, SMT_INT_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [32, 1, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 8] |
| [0, 0, 0, 0, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, SMT_BV64_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [32, 1, SMT_CHECKED_EXPLICIT, -1, -1, -1, 0, 8] |
| [0, 0, 0, 0, 0, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, 0, 0, SMT_BV64_EXPLICIT, -1, -1, -1, 0, 0, 0, 0, 0, 0, 0, 0] | [0, 0, SMT_BV64_EXPLICIT, -1, -1, -1, 0, 0] |

### `detect_plate_cycle(node_count: int, edges: buf) -> int`

Runs cycle detection over a directed Plate include graph, returning `1` if a cycle exists and `0` if acyclic.

#### Contracts
- Given `0 <= node_count <= 256`
- Returns `0 <= result <= 1`

#### Examples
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

#### Contracts
- Given `0 <= local_count <= fn_count`
- Given `fn_count <= 256`
- Given `len(fn_effs) >= fn_count`
- Returns `len(result) == 4 + fn_count * 2`

#### Examples
| fn_count | local_count | fn_effs | edges | returns |
| --- | --- | --- | --- | --- |
| 4 | 1 | [0, 0, 1, 0] | [0, 1, 0, 2, 3, -1] | [STATUS_OK, 1, -1, 0, 1, 1, 0, 0, 65535, 0, 65535, 65535] |
| 3 | 1 | [0, 0, 1] | [0, 1, 0, 1, 2, -1] | [ERR_CAP_ATTENUATION, 2, 2, 1, 1, 1, 1, 65535, 0, 0] |
| 3 | 1 | [1, 0, 1] | [0, 1, 1, 1, 2, -1] | [STATUS_OK, 2, -1, 0, 1, 1, 1, 65535, 1, 1] |

### `filter_wasm_exports(wasm: bytes, allow_names: bytes) -> bytes`

Filters Section 7 (Export Section) of a WebAssembly 1.0 binary so only non-function exports (`memory`, `__arena_ptr`, etc.) and function exports (`kind == 0`) matching a ULEB32 length-prefixed entry (`[uleb32(len)][utf8 bytes]...`) in `allow_names` remain. Returns empty `bytes` if the input header, sections, duplicate Section 7, export kind (`> 3`), allowlist framing, or LEB128 integers are malformed.

#### Contracts
- Returns `len(result) <= len(wasm) + 16`

#### Examples
| wasm | allow_names | returns |
| --- | --- | --- |
| "" | "" | "" |
| "bad" | "\x01f" | "" |
| "\0asm\x01\0\0\0" | "" | "\0asm\x01\0\0\0" |
| "\0asm\x01\0\0\0\x07\x01\0\x07\x01\0" | "" | "" |

### `collect_module_callees(src: bytes, ast: buf) -> bytes`

Scans a parsed `.trn` module AST (`sexpr_lexer` -> `sexpr_parser`) and returns newline-delimited `fn_name\tcallee_name\n` edges for every `(call <callee> ...)` inside each `(fn ...)` definition (contracts, invariants, termination measures, and body). Returns empty `bytes` if `ast` is malformed or empty.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| src | ast | returns |
| --- | --- | --- |
| "" | [] | "" |
| "(module m)" | [1, 0, 0, 0] | "" |

### `rewrite_dep_module(src: bytes, ast: buf, ns: bytes) -> bytes`

Rewrites a parsed dependency `.trn` module for cross-plate linking under namespace `ns`: mangles local `struct`/`enum` names (`Dep_<ns>__<Name>`) and field/param/return/constructor references, qualifies intra-module `(call ...)` targets with `<ns>::`, and inlines module `(const ...)` literals while respecting lexical shadowing (`params`, `result` in `ens`, `let`/`let_mut`/`join`, `match` bindings, and `forall` binders). Returns empty `bytes` if `ast` is malformed or output exceeds bounds.

#### Contracts
- Returns `len(result) >= 0`

#### Examples
| src | ast | ns | returns |
| --- | --- | --- | --- |
| "" | [] | "a/b" | "" |
| "(module m)" | [1, 0, 0, 0] | "a/b" | "" |
