# compiler/ir_opt

Self-hosted IR optimization pass consuming `(src: bytes, ast: buf)` from `compiler/sexpr_lexer` and `compiler/sexpr_parser` (after static checking and Z3 verification) and emitting semantics-preserving optimized Terrane IR (`bytes`) prior to `compiler/wasm_emit` and native codegen backends. Performs 64-bit constant folding & `(const ...)` / immutable-`let` constant propagation, algebraic identities & power-of-two multiply strength reduction (`(mul x 2^k) -> (shl x k)`), constant control-flow folding (including `(if ...)` and constant-scrutinee `(switch ...)` folding), call-count- and loop-aware hygienic pure leaf helper inlining (bottom-up up to depth 3, including single-expression `if`-condition inlining), and scalar replacement of small non-escaping local value structs (`<= 8` fields), while erasing zero-cost `(ghost_fn ...)` and `(lemma ...)` proof-only forms.

## Dependencies
- `compiler/tokens` (allow: `pure`)

## Limits
- Wasm size: <= 56 KB

## Behavior

### `pow2_shift(v: int) -> int`

Returns the exact shift amount `k` (`1 <= k <= 62`) when `v == (1 << k)` is a positive power of two greater than `1`, or `-1` otherwise.

- Returns `result == -1 or (1 <= result <= 62 and (1 << result) == v)`

| v | returns |
| --- | --- |
| -8 | -1 |
| 0 | -1 |
| 1 | -1 |
| 2 | 1 |
| 3 | -1 |
| 4 | 2 |
| 8 | 3 |
| 16 | 4 |
| 1024 | 10 |
| 1025 | -1 |
| 4611686018427387904 | 62 |

#### Fuzz (40 runs, `v`: int(-1000..=100000))
- `pow2_shift(v) == -1 or (1 <= pow2_shift(v) <= 62 and (1 << pow2_shift(v)) == v)`

### `optimize_ir(src: bytes, ast: buf) -> bytes`

Optimizes a parsed Terrane `(module ...)` AST into semantics-preserving canonical `.trn` source bytes ready for `compiler/wasm_emit`, preserving all exported function `(req ...)` guards and returning `src` unchanged if `ast` is invalid or empty.

- Returns `len(result) >= 0`

| src | ast | returns |
| --- | --- | --- |
| "" | [1, 0, -1, 0] | "" |

### `lift_closures(src: bytes, ast: buf) -> bytes`

Desugars inline `(lambda FType [(cap (v T)...)] (params ...) body...)` expressions into top-level `(struct __LamEnv_N ...)` environment structs, lifted `(fn __lam_N ...)` functions, and `(fn_ref ...)` / `(closure ...)` values so `smt_vcgen`, `ir_opt`, `wasm_emit`, and native backends verify and compile every lambda uniformly. Returns `src` unchanged when no `(lambda ...)` form is present.

- Returns `len(result) >= 0`

| src | ast | returns |
| --- | --- | --- |
| "" | [1, 0, -1, 0] | "" |
