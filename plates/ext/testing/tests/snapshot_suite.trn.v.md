# ext/testing/tests/snapshot_suite

Native test suite for `ext/testing/snapshot` (`snapshot_normalize_lf`, `snapshot_compare`,
`snapshot_unified_diff`).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/testing` (allow: `alloc`)

## Tests

### `test_snapshot_normalize_compare_and_diff() -> bool`
Verifies CRLF normalization, exact comparison, empty diff on match, and unified diff output on added/modified/removed lines.
