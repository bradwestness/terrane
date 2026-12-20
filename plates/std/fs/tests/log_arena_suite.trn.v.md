# std/fs/tests/log_arena_suite

Native Terrane unit tests for `std/fs/log_arena` covering 4 KB-aligned frame coalescing,
Castagnoli CRC-32C integrity checks, `"TLAP"` and `"TLAS"` boundary padding (including exact
0/8/16/24-byte tails), multi-block frames, buffer reset reuse, mid-file crash-hole watermark
recovery, trailing `fallocate` zero space handling, and torn-write/bitflip corruption detection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/fs` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_coalesce_seal_and_edge_padding() -> bool`

Verifies multi-stream coalescing, CRC-32C verification, `arena_reset` buffer reuse, and exact
0-byte, 8-byte (`"TLAS"`), 16-byte (`"TLAS"`), and >=24-byte (`"TLAP"`) 4 KB boundary sealing.

### `test_crash_hole_corruption_and_fallocate_recovery() -> bool`

Verifies `scan_log_recovery` across a 6-block (24 KB) simulated multi-writer log containing valid
blocks, a mid-file zero-filled stall hole, a 1-bit corrupted block, a multi-block 6 KB frame,
and trailing `fallocate` zero-filled blocks.
