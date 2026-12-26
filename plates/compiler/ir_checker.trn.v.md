# compiler/ir_checker

Full static semantic checker validating module structure, types, linear ownership (`val`/`mv`/`mut`/`ref`, moving owned/mutable resources on `(let x y)`, tracking root-origin & field-level mutable borrows on `(let f (get s field))` with Stacked-Borrows invalidation on overlapping re-access, requiring linear ownership for `mem.free_buf`/`mem.free_bytes` with safe detach on `(set_field ...)` replacement, and rejecting moving a resource field out of a struct with `E0202`), exclusive & concurrent (`join`/`race`) aliasing (including root-origin same-call aliasing, `thread.spawn` signature/effect/type checking with `mut`-borrow rejection and parent-side read-only freezing, and rejecting `mut`/`mv` calls inside short-circuiting `(and ...)`, `(or ...)`, and `(implies ...)` operands with `E0204`), zero-copy borrowed subslices (`subslice_bytes`/`subslice_buf`), nested scoped arena non-escape (`arena_scope` across aliases, struct fields, `match` payloads, and lambdas), pure scalar value structs (`1..=8` scalar fields, non-nested, non-`mut`-param, zero `alloc` required) alongside arena-backed structs (up to 256 structs, 2048 struct fields, 64 enums, 256 enum variants), first-class function types and closures (`(fn_type ...)`, `(fn_ref ...)`, `(closure ...)`, `(lambda ...)`, and `(call_fn ...)` with capability effect-row subtyping), enum exhaustiveness (`match`), flat multi-way integer dispatch (`(switch expr (case K ...) [(default ...)])` with duplicate-key and post-default arm checks), strict `(if cond (then ...) (elif ...)* [(else ...)])` branch-shape validation, up to 1024 `const` declarations & immutability (1024-slot lexical environment) with explicit table-capacity diagnostics, capability/effect boundaries (including pure-contract exclusion, erased zero-cost `(ghost_fn ...)` spec-only helpers, and `(lemma ...)` proof invocations), unrecognized expression operators and unknown `(host ...)` intrinsics (`E0103`), reserved literal binding names (`true`, `false`, `unit`), structured loops, and typed holes over `(src: bytes, ast: buf)` from `compiler/sexpr_lexer` and `compiler/sexpr_parser`.

## Limits
- Wasm size: <= 64 KB
- Fuel: <= 10,000

## Behavior

### `check_module(src: bytes, ast: buf) -> buf`

Validates a parsed Terrane module's structure, types, linear ownership, aliasing, enum exhaustiveness, string literal escapes (`\n`, `\r`, `\t`, `\0`, `\\`, `\"`, `\xHH`), capabilities/effects, constants, loops, and typed holes, returning a structured diagnostic summary buffer.

### `check_complexity(src: bytes, ast: buf, max_params: int, max_branches: int, max_loop_depth: int, max_fn_lines: int, max_file_lines: int) -> buf`

Validates structural complexity and proof-cost ceilings on an unlinked Terrane module (`E0401` max fn params, `E0402` max fn branches, `E0403` max loop depth, `E0404` max fn lines, `E0405` max file lines), applying Pit-of-Success defaults (`8`, `30`, `3`, `150`, `600`) for any non-positive ceiling argument.

### `effect_bit(h: int, length: int) -> int`

Maps a hashed effect identifier (`io`, `clock`, `rng`, `alloc`, `async`, `fs`, `http`, `db`, `net`, `smt`, `wasm`) and byte length to its capability bitmask.

- Returns `0 <= result <= 8192`

| h | length | returns |
| --- | --- | --- |
| 92357207 | 2 | 1 |
| 207625634015985 | 5 | 2 |
| 12098948538 | 3 | 4 |
| 207625044966224 | 5 | 8 |
| 207625060925823 | 5 | 16 |
| 92356818 | 2 | 32 |
| 1584939882349 | 4 | 64 |
| 92356539 | 2 | 128 |
| 12098878728 | 3 | 256 |
| 12098965581 | 3 | 512 |
| 1584973277521 | 4 | 1024 |
| 12098741560 | 3 | 8192 |
| 0 | 0 | 0 |

### `host_op_effect_bit(h: int, length: int) -> int`

Maps a hashed host intrinsic or structured-async form name (e.g. `io.write_bytes`, `clock.now`, `rng.next_i64`, `async.sleep_ms`, `chan.send`, `fs.read_bytes`, `http.get`, `db.get`, `net.connect`, `smt.solve`, `wasm.exec`, `ffi.open`, `scope`, `join`, `race`) to its required effect bit.

- Returns `0 <= result <= 8192`

| h | length | returns |
| --- | --- | --- |
| 5215548067070484 | 12 | 1 |
| 386503186720061 | 9 | 2 |
| 6379559233253083 | 12 | 4 |
| 207625044966224 | 5 | 8 |
| 2609150679696376 | 11 | 8 |
| 1839627564808509 | 14 | 16 |
| 1565104370295650 | 11 | 16 |
| 207630325783599 | 5 | 16 |
| 1584944291283 | 4 | 16 |
| 1584962034962 | 4 | 16 |
| 8233067290363597 | 8 | 16 |
| 6675103734692535 | 9 | 16 |
| 6675103732443021 | 9 | 16 |
| 740256838602989 | 10 | 16 |
| 8233067290329266 | 8 | 16 |
| 6979577074317786 | 14 | 16 |
| 3674350325379528 | 9 | 32 |
| 6857210659032054 | 13 | 32 |
| 5296915615800667 | 11 | 32 |
| 2937490396805435 | 14 | 32 |
| 3674306156895383 | 9 | 32 |
| 2597561702041113 | 8 | 64 |
| 7014210562373513 | 9 | 64 |
| 7541875047289818 | 16 | 64 |
| 177395780320195 | 6 | 128 |
| 177395780303559 | 6 | 128 |
| 177395780460104 | 6 | 128 |
| 8110018996129946 | 9 | 128 |
| 3003267331874012 | 11 | 256 |
| 6494109454372098 | 8 | 256 |
| 6494109452122584 | 8 | 256 |
| 4051603880848718 | 9 | 256 |
| 1646363437469722 | 9 | 512 |
| 7353409677200226 | 9 | 1024 |
| 1202238009118968 | 8 | 8192 |
| 12345 | 3 | 0 |

### `is_ident_start(ch: int) -> bool`

Returns `true` if byte `ch` is a valid starting character for a Terrane identifier.

### `is_ident_cont(ch: int) -> bool`

Returns `true` if byte `ch` is a valid continuation character for a Terrane identifier.
