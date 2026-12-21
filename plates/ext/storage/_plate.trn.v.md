# ext/storage

First-party, Z3-verified application storage libraries built strictly on `std/`:
- `ext/storage/cache` (`Only: alloc, clock, fs`) — durable TTL key-value cache with age tracking
  and stale-on-error fallback over `std/db/file_store` + `std/time/clock`
- `ext/storage/wal_kv` (`Only: alloc, fs`) — crash-safe, Castagnoli CRC-32C checksummed, 4 KB
  block-aligned append-only WAL key-value store with torn-tail recovery over `std/fs/log_arena`

## Permissions
- Only: `alloc, clock, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/db` (allow: `alloc, fs`)
- `std/fs` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
