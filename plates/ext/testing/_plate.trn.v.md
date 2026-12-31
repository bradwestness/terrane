# ext/testing

Pure-Terrane testing utilities (`Only: alloc, fs, io`) built on `std/core`, `std/alloc`, `std/fs`,
and `std/io`:
- `ext/testing/snapshot` — cross-platform LF-normalized golden snapshot assertions
  (`snapshot_normalize_lf`, `snapshot_compare`, `snapshot_unified_diff`, `assert_snapshot_at`,
  `assert_snapshot` honoring `UPDATE_SNAPSHOTS=1`) for deterministic regression testing of HTML,
  JSON, SQL, CLI tables, and generated code.

## Permissions
- Only: `alloc, fs, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/io` (allow: `alloc, io`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `ext/testing/snapshot::assert_snapshot("tests/snapshots/output.snap", actual)` to verify deterministic text/HTML/JSON/SQL outputs against checked-in golden files, and re-run with `UPDATE_SNAPSHOTS=1` to accept intentional changes.
