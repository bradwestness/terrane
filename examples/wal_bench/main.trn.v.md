# wal_bench/main

Standalone native multi-writer lock-free WAL benchmark (`wal_bench`).

## Permissions
- Only: `alloc, async, clock, fs, io`

## Dependencies
- `std/async` (allow: `alloc, async`)
- `std/fs` (allow: `alloc, fs`)
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `main(args: bytes) -> int`

Runs 4 concurrent OS writer threads (3 high-throughput coalescing writers + 1 low-traffic
timer-driven tail-latency flusher) against a pre-allocated 4 KB-aligned direct-I/O WAL file
(path from `args`, defaulting to `"wal_bench.log"`), verifies 100% of interleaved frames and
the committed watermark via `std/fs/log_arena::scan_log_recovery`, prints a summary line, and
returns `0` on success.
