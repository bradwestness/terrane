# std/core/tests/core_suite

Cross-plate tests exercising `Only: pure` `std/core` (`parse`, `sort`, `cursor`) from an
`Only: alloc` test harness without weakening `std/core`'s pure capability ceiling.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `schedule_from_text(src: bytes) -> buf`

Parses whitespace-separated integer priorities with `std/core/parse` and drains them in min-heap order via `std/alloc/heap`.

| src | returns |
| --- | --- |
| "30 10 20 10" | [1, 3, 2, 0] |

### `test_sort_and_binary_search() -> bool`

Allocates an unsorted array, sorts it in-place with `std/core/sort::sort_i64`, and verifies `is_sorted`, `lower_bound`, and `binary_search`.

### `format_u64_case(v: int) -> bytes`

Formats `v` as an unsigned 64-bit decimal via `std/alloc/str_buf::str_buf_push_u64` (backed by `std/core/fmt::write_u64`).

| v | returns |
| --- | --- |
| 0 | "0" |
| 9 | "9" |
| 42 | "42" |
| 9223372036854775807 | "9223372036854775807" |
| -9223372036854775808 | "9223372036854775808" |
| -1 | "18446744073709551615" |

### `format_u64_clamped(v: int) -> bytes`

Verifies `std/core/fmt::write_u64` clamps cleanly when the destination buffer is shorter than `u64_decimal_len(v)`.

| v | returns |
| --- | --- |
| -1 | "1844" |
| 42 | "42" |
