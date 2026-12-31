# ext/testing/snapshot

Deterministic, cross-platform golden snapshot testing (`Only: alloc, fs, io`) with automatic
`\r\n` -> `\n` normalization, line-oriented unified diff formatting (`snapshot_unified_diff`), and
`UPDATE_SNAPSHOTS=1` golden file refresh (`assert_snapshot`).

## Permissions
- Only: `alloc, fs, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/io` (allow: `alloc, io`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `snapshot_normalize_lf(src: bytes) -> bytes`

Normalizes Windows `\r\n` line endings in `src` to Unix `\n` for OS-independent snapshot
comparisons.

- Returns `len(result) <= len(src)`

| src | returns |
| --- | --- |
| "a\r\nb\r\n" | "a\nb\n" |
| "plain\n" | "plain\n" |
| "" | "" |

### `snapshot_compare(expected: bytes, actual: bytes) -> bool`

Returns `true` iff `expected` and `actual` match byte-for-byte after `\r\n` -> `\n` normalization.

| expected | actual | returns |
| --- | --- | --- |
| "hello\nworld" | "hello\r\nworld" | true |
| "hello\nworld" | "hello\nwelt" | false |

### `snapshot_unified_diff(name: bytes, expected: bytes, actual: bytes) -> bytes`

Produces a compact line-by-line unified diff between LF-normalized `expected` and `actual`
(`--- expected/<name>`, `+++ actual/<name>`, `- <expected_line>`, `+ <actual_line>`), returning
`""` when `expected` and `actual` are identical.

- Returns `len(result) >= 0`

| name | expected | actual | returns |
| --- | --- | --- | --- |
| "same" | "a\nb\n" | "a\r\nb\r\n" | "" |
| "t" | "a\n" | "b\n" | "--- expected/t\n+++ actual/t\n-1 | a\n+1 | b\n" |

### `assert_snapshot_at(path: bytes, actual: bytes, update: bool) -> bool`

Compares `actual` against the golden snapshot file at `path`. When `update == true`, writes
LF-normalized `actual` to `path` and returns `true`. Otherwise reads `path` and compares via
`snapshot_compare`, writing the unified diff (and `UPDATE_SNAPSHOTS=1` hint) to `stderr` and
returning `false` on missing file or mismatch.

- Unchecked: `reads/writes golden snapshot file via std/fs/file and reports diff on stderr`

### `assert_snapshot(path: bytes, actual: bytes) -> bool`

Checks the `UPDATE_SNAPSHOTS` environment variable (`"1"`, `"true"`, or `"yes"` enables update
mode) and delegates to `assert_snapshot_at`.

- Unchecked: `reads UPDATE_SNAPSHOTS env var and delegates to assert_snapshot_at`
