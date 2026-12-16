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
