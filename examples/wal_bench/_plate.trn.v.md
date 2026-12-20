# wal_bench

Multi-threaded lock-free zero-copy Write-Ahead Log (WAL) benchmark demonstrating Terrane's
full async storage pipeline:

1. **User-Space Coalescing:** Four OS worker threads pack interleaved records into private
   4 KB-aligned `std/fs/log_arena::LogArena` buffers allocated in per-thread lock-free bump
   arenas (`r14` / `x27`).
2. **Lock-Free Offset Reservation:** Each worker claims exclusive contiguous 4 KB-aligned
   byte ranges via a single hardware `atomic_reserve_aligned` (`lock xadd` on x86-64;
   ARMv8.0 LL/SC `ldaxr`/`stlxr` on ARM64) with zero mutexes.
3. **Pre-Allocated Direct Storage:** The WAL file is pre-sized upfront via `std/fs/direct`
   (`fallocate` / `F_PREALLOCATE` / `SetEndOfFile`) and opened with `O_DIRECT` / `F_NOCACHE` /
   `FILE_FLAG_NO_BUFFERING`.
4. **Registered-Buffer `io_uring` DMA + Tail-Latency Timer Flush:** Workers submit batches
   via `std/fs/io_uring` (`IORING_REGISTER_BUFFERS` + `WRITE_FIXED` on Linux, automatic
   `pwritev2` fallback on macOS/Windows), including a timer-driven tail-latency flusher using
   `std/time/clock`.
5. **Crash/Watermark Verification:** After joining all threads, `main` reads back the file
   and verifies every Castagnoli CRC-32C frame and watermark via `scan_log_recovery`.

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
