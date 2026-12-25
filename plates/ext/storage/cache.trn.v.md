# ext/storage/cache

Durable TTL key-value cache with monotonic timestamping and stale-on-error support built over
`std/db/file_store` and `std/time/clock`.

## Permissions
- Only: `alloc, clock, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/db` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Lightweight file-backed TTL KV cache (`Only: alloc, clock, fs`) with stale-on-error fallback; ideal for caching upstream API responses when a full SQL database is unnecessary.

## Behavior

### `cache_get(db_path: bytes, key: bytes, ttl_s: int) -> CacheLookup`

Reads cached entry `key` from `db_path`, returning `CacheLookup { found, fresh, age_ms, value }`
where `fresh` is `true` iff `found` and `0 <= age_ms < clamp(ttl_s, 0, 86400) * 1000`. Preserves
`value` even when stale so callers can implement stale-on-error fallback.

### `cache_put(db_path: bytes, key: bytes, value: bytes) -> bool`

Stamps `value` with `std/time/clock::now_ms()` and persists it atomically under `key` in `db_path`.

### `cache_delete(db_path: bytes, key: bytes) -> bool`

Removes `key` from `db_path`.
