# compiler/smt_vcgen

SMT-LIB2 Verification Condition (VC) generator supporting unbounded mathematical `Int` (`mode = 0`), checked 64-bit signed overflow verification (`mode = 1`, with truncating-toward-zero `tdiv`/`trem`, mod-64 masked shifts, bijective `int2bv(s64_of_bv(x)) -> x`, and `(= (s64_of_bv x) (s64_of_bv y)) -> (= x y)` bitwise cancellation), exact 64-bit two's-complement `(_ BitVec 64)` proof mode (`mode = 2`), path-conditioned short-circuiting `(and ...)`, `(or ...)`, and `(implies ...)` verification, Z3 loop and recursion termination proofs via `(decreases <expr>)` (including fail-closed direct and mutual call-graph cycle detection per VerifiedMark §6.4), sound `mut`-parameter framing (including Context-Struct `(get ctx field)` copy-on-write field updates, recursive expression loop havoc across loop bodies and conditions, and closure precondition & captured-state havoc — including inductive base-case + `(ens ...)`-preservation verification for captured mutable/struct invariants) with `(old <expr>)` pre-state evaluation and copy-on-write struct handles, and SMT Array theory with quantified `(forall <var> <lo> <hi> <body>)` slice contracts (`load`/`load_u8`/`store`/`store_u8`), alongside up to 1024 `const` declarations, hexadecimal & floating-point literals, structs (up to 64 structs and 512 fields, including struct-field buffer-length tracking up to 1024 tracked buffers, dead-branch `blen`/`fld` reclamation, `if`/`match`/`switch`/`race` field + buffer-length phi merging, guarded per-arm assumption preservation and live-arm disjunctions on `match`/`switch` joins, and monotonic unconditional domain axioms for lazily initialized buffer lengths and enum tags), enums (up to 64 enums and 256 variants; `make`/`is`/`tag` with heterogeneous payload sorts and post-`if`/`match` tag & payload merging), exhaustive `match`, flat multi-way integer `(switch expr (case K ...) [(default ...)])` with disjoint single-level equality guards, sort-preserving loop havoc (including nested `mut`-param calls and `call_fn`), lexical `(scope ...)` shadowing, erased `(ghost_fn ...)` spec-only lemmas with `(lemma ...)` precondition-checked invocations, and structured `async` concurrency (`scope`, `join`, `race`, `async.sleep_ms`). Consumes `(src: bytes, ast: buf)` from `compiler/sexpr_lexer` and `compiler/sexpr_parser` and emits self-contained UTF-8 SMT-LIB2 proof obligation scripts (`;@@QUERY ...`).

## Limits
- Fuel: <= 10,000

## Behavior

### `generate_vcs(src: bytes, ast: buf) -> bytes`

Lowers a parsed Terrane module into a stream of self-contained SMT-LIB2 verification queries (`;@@QUERY ...`) using default mathematical `Int` semantics (`mode = 0`), accounting for `\n`, `\r`, `\t`, `\0`, `\\`, `\"`, and `\xHH` string literal escape byte lengths. Fails closed with a `;@@ERROR ...` sentinel line if the internal string pool or query output buffer saturates instead of silently truncating a query.

### `generate_vcs_mode(src: bytes, ast: buf, mode: int) -> bytes`

Lowers a parsed Terrane module into SMT-LIB2 verification queries under the requested arithmetic proof mode: `0` = unbounded mathematical `Int`, `1` = checked 64-bit signed overflow (`add`/`sub`/`mul`/`neg`/`div`/`rem` + 64 MiB `alloc` bounds), `2` = exact 64-bit two's-complement `(_ BitVec 64)` (wrapping arithmetic, truncating `bvsdiv`/`bvsrem`, masked shifts, `div_no_overflow`, and 64 MiB `alloc` bounds). Appends a `;@@STATS pool_used=<U> pool_cap=<C>` telemetry footer on success, or emits a `;@@ERROR ...` sentinel line if the internal string pool or query output buffer overflows.

- Given `0 <= mode <= 2`
- Returns `len(result) >= 0`

### `generate_vcs_mode_skip(src: bytes, ast: buf, mode: int, skip_mask: buf) -> bytes`

Same as `generate_vcs_mode`, except top-level function `fi` (`0 <= fi < len(skip_mask)`) is skipped during VC body emission whenever `skip_mask[fi] != 0`, while its signature, `(req)`/`(ens)`/`(decreases)` contracts, and call-graph edges remain active for modular verification of all unskipped functions.

- Given `0 <= mode <= 2`
- Returns `len(result) >= 0`
- Unchecked: `takes parsed AST buffer from compiler/sexpr_parser; covered by native CLI per-function incremental verification tests`

### `sort_of_type(h: int, length: int) -> int`

Maps a hashed Terrane IR type name (`bool`, `buf`, `i64`, etc.) to its internal SMT sort tag.

| h | length | returns |
| --- | --- | --- |
| 1584926307339 | 4 | 1 |
| 12098735219 | 3 | 2 |
| 12098786702 | 3 | 0 |

### `binop_smt_tag(h: int, length: int) -> int`

Maps a hashed Terrane binary operator name to its SMT-LIB2 encoding tag.

| h | length | returns |
| --- | --- | --- |
| 12098655488 | 3 | 1 |
| 12098707644 | 3 | 4 |
| 92356685 | 2 | 12 |
| 5250162098693846 | 7 | 20 |
| 0 | 1 | 0 |
