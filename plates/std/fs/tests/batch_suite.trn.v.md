# std/fs/tests/batch_suite

Integration tests for `std/fs/batch`: multi-file `read_files_batch` (including missing and empty
files), positional `write_ranges_batch` with linked `fdatasync`, and batched `read_ranges_batch`.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/fs` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_batch_files_and_ranges() -> bool`

Exercises `read_files_batch` on multiple files (including missing and empty files) plus
`write_ranges_batch` / `read_ranges_batch` round-trips over `std/fs/direct`.
