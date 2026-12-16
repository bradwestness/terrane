# std/async/once

Write-once lazy initialization cell (`OnceCellI64`) with Z3-proved immutability after first
initialization.

## Behavior

### `once_new() -> OnceCellI64`

Allocates an uninitialized `OnceCellI64`.

- Returns `result.initialized == false`

### `once_is_set(c: OnceCellI64) -> bool`

Returns `true` iff `c` has been initialized.

- Returns `result == c.initialized`

### `once_set(c: OnceCellI64, val_in: int) -> bool`

Initializes `c` with `val_in` iff unset (returning `true`); subsequent calls are no-ops returning `false` without modifying `c.value`.

- Returns `c.initialized == true and c.value == if old(c.initialized) { old(c.value) } else { val_in }`

### `once_get_or(c: OnceCellI64, default_val: int) -> int`

Returns `c.value` if initialized, or `default_val` otherwise.

### `once_get_or_init(c: OnceCellI64, fallback_val: int) -> int`

Initializes `c` with `fallback_val` if unset and returns the permanently stored value.

- Returns `c.initialized == true and c.value == if old(c.initialized) { old(c.value) } else { fallback_val } and result == c.value`

### `once_demo(first: int, second: int) -> int`

Initializes a `OnceCellI64` with `first`, attempts a second write with `second`, and returns the stored value (Z3-proved equal to `first`).

- Returns `result == first`

| first | second | returns |
| --- | --- | --- |
| 42 | 99 | 42 |
| -5 | 10 | -5 |
| 0 | 1 | 0 |

#### Fuzz (20 runs, `a`: int(-1000..=1000), `b`: int(-1000..=1000))
- `once_demo(a, b) == a`
