# native/common/regalloc

Loop-weighted GPR register allocator, leaf-function classifier, and pure straight-line
leaf-helper inline analyzer shared across all native ISA backends (`x64_isa` and `a64_isa`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 12 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Overflow: checked

## Behavior

### `is_leaf_fn(src: bytes, ast: buf, body_n: int) -> bool`

Returns `true` when `body_n` makes no calls, runtime allocations, copies, arena scopes, or
closures, making caller-saved GPRs safe to pin across the entire function body.

- When `body_n < 0`, returns `result == false`

| src | ast | body_n | returns |
| --- | --- | --- | --- |
| "body" | [0, 2, 0, 0, 72057594037927936, 0, 1, -1, 216172782113783808, 4, -1, -1] | 0 | true |
| "call" | [0, 2, 0, 0, 72057594037927936, 0, 1, -1, 216172782113783808, 4, -1, -1] | 0 | false |

### `is_leaf_fn_ctx(ctx: native/common/state::EmitState, src: bytes, ast: buf, body_n: int) -> bool`

Zero-allocation variant of `is_leaf_fn` reusing `ctx.tables` scratch space.

- When `body_n < 0`, returns `result == false`
- Unchecked: `uses EmitState.tables scratch without heap allocation; exercised by native E2E suites`

### `plan_fn_reg_locals(ctx: native/common/state::EmitState, src: bytes, ast: buf, params_n: int, body_n: int, max_regs: int) -> int`

Scans a function's parameter list and body AST once to compute loop-weighted variable hotness,
pin up to `max_regs` unshadowed hot locals into hardware GPRs (`st[102]`), and size the minimal
16-byte-aligned stack frame (`st[103]`). Returns the number of pinned registers.

- Returns `0 <= result <= 15`
- Unchecked: `mutates EmitState.st and EmitState.tables pin tables; returning 0 is valid for non-loop ASTs`

### `analyze_leaf_inlines(ctx: native/common/state::EmitState, src: bytes, ast: buf) -> unit`

Marks pure, straight-line, small leaf functions (`<= 4` params, `<= 32` AST nodes, no calls or
allocations) in `OFF_FN_LEAF` for direct inline expansion at call sites.

- Unchecked: `mutates EmitState.tables leaf-inline flags in place; exercised by native E2E suites`

### `is_fn_leaf_inline(ctx: native/common/state::EmitState, fidx: int) -> bool`

Returns `true` iff function `fidx` was marked safe for direct leaf inlining.

- When `fidx < 0 or fidx >= 4096`, returns `result == false`
- When `0 <= fidx < 4096`, returns `result == (load(ctx.tables, 271296 + fidx) == 1)`
