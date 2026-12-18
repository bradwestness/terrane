# std/alloc/tests/containers_suite

Cross-module integration tests composing `std/alloc/result`, `std/alloc/deque`,
`std/alloc/set`, `std/alloc/str_buf`, `std/alloc/str_map`, `std/alloc/bitset`,
`std/alloc/clock_cache`, `std/alloc/btree_map`, and `std/core/{cursor,sort}`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Fuel: <= 1,000,000

## Tests

### `safe_ratio(a: int, b: int, fallback: int) -> int`

Composes `std/alloc/result::checked_div` and `result_unwrap_or` across plates.

| a | b | fallback | returns |
| --- | --- | --- | --- |
| 42 | 6 | -1 | 7 |
| 42 | 0 | -99 | -99 |

### `route_and_format(cmd: bytes) -> bytes`

Composes `std/core/cursor`, `std/alloc/str_map`, `std/alloc/set`, `std/alloc/deque`, and `std/alloc/str_buf`.

- Given `len(cmd) <= 64`

| cmd | returns |
| --- | --- |
| "  check  " | "{\"cmd\":\"check\",\"id\":1,\"unique\":2,\"front\":10}" |
| "prove" | "{\"cmd\":\"prove\",\"id\":2,\"unique\":2,\"front\":10}" |
| "unknown" | "{\"cmd\":\"unknown\",\"id\":-1,\"unique\":2,\"front\":10}" |

### `test_btree_clock_cache_bitset_and_sort() -> bool`

Composes `std/core/sort`, `std/alloc/bitset`, `std/alloc/clock_cache`, and `std/alloc/btree_map` in a single linked module.

### `test_str_buf_as_bytes() -> bool`

Exercises zero-copy `std/alloc/str_buf::str_buf_as_bytes` parity with `str_buf_finish`.
