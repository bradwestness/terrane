# tools/common/cache

Compact sharded Z3 proof cache (`256` fixed `.idx` shards capped at `1,024` entries / `64 KiB`
each = `16 MiB` hard ceiling), automatic bounded FIFO eviction for `.terrane/cache/{artifacts,trno,aot}`,
and `terrane clean [--all]` workspace cache cleanup.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `proof_shard_path(key_hex: bytes) -> bytes`

Maps a 64-character lowercase hex proof digest to its compact 256-bucket shard path
`.terrane/cache/proofs/s<b0><b1>.idx`, or `""` if `key_hex` is not valid 64-hex.

- Returns `len(result) == 0 or len(result) == 29`

| key_hex | returns |
| --- | --- |
| "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | ".terrane/cache/proofs/saf.idx" |
| "001349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | ".terrane/cache/proofs/s00.idx" |
| "badkey" | "" |

### `proof_cache_has(key_hex: bytes) -> bool`

Returns `true` iff `key_hex` is recorded in its compact `.terrane/cache/proofs/s<xx>.idx` shard
(or in a legacy `.terrane/cache/proofs/<key_hex>.ok` file).

- Unchecked: `reads live filesystem proof shard index; covered by native CLI cache integration tests`

### `proof_cache_put(key_hex: bytes) -> unit`

Records `key_hex` in its compact `.terrane/cache/proofs/s<xx>.idx` shard if absent, trimming the
oldest `512` entries whenever a shard reaches `1,024` entries (`64 KiB`) so the proof cache stays
permanently bounded under `16 MiB`.

- Unchecked: `writes live filesystem proof shard index with bounded rollover; covered by native CLI cache integration tests`

### `fn_proof_shard_path(key_hex: bytes) -> bytes`

Maps a 64-character lowercase hex per-function proof digest to its compact 256-bucket shard path
`.terrane/cache/proofs/f<b0><b1>.idx`, or `""` if `key_hex` is not valid 64-hex.

- Returns `len(result) == 0 or len(result) == 29`

| key_hex | returns |
| --- | --- |
| "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | ".terrane/cache/proofs/faf.idx" |
| "001349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | ".terrane/cache/proofs/f00.idx" |
| "badkey" | "" |

### `fn_proof_cache_get(key_hex: bytes) -> int`

Looks up per-function proof digest `key_hex` in `.terrane/cache/proofs/f<xx>.idx`, returning the
cached proved obligation count (`>= 0`) on hit or `-1` on miss.

- Returns `result >= -1`
- Unchecked: `reads live filesystem per-function proof shard index; covered by native CLI incremental cache tests`

### `fn_proof_cache_put(key_hex: bytes, count: int) -> unit`

Records `(key_hex, count)` (`0 <= count <= 99999999`) in `.terrane/cache/proofs/f<xx>.idx` with
bounded `1,024 -> 512` rollover so per-function incremental proof caches stay permanently bounded.

- Unchecked: `writes live filesystem per-function proof shard index; covered by native CLI incremental cache tests`

### `proof_cache_batch_has(keys_buf: bytes, count: int, hits: buf) -> unit`

Checks `count` packed 64-byte hex proof keys (`keys_buf[i*64..i*64+64]`) against their sharded
`.terrane/cache/proofs/s<xx>.idx` files (reading each touched shard at most once), setting
`hits[i] = 1` on cache hit and `0` on miss.

- Given `0 <= count <= 16384 and count * 64 <= len(keys_buf) and count <= len(hits)`
- Unchecked: `reads live filesystem proof shard indices in batch; covered by native CLI cache integration tests`

### `proof_cache_batch_put(keys_buf: bytes, count: int) -> unit`

Records `count` packed 64-byte hex proof keys into their sharded `.terrane/cache/proofs/s<xx>.idx`
files, reading and rewriting each touched shard at most once with bounded `1,024 -> 512` rollover.

- Given `0 <= count <= 16384 and count * 64 <= len(keys_buf)`
- Unchecked: `writes live filesystem proof shard indices in batch; covered by native CLI cache integration tests`

### `fn_proof_cache_batch_get(keys_buf: bytes, count: int, counts_out: buf) -> unit`

Looks up `count` packed 64-byte hex per-function proof keys in `.terrane/cache/proofs/f<xx>.idx`
(reading each touched shard at most once), storing the cached proved count (`>= 0`) or `-1` in `counts_out[i]`.

- Given `0 <= count <= 4096 and count * 64 <= len(keys_buf) and count <= len(counts_out)`
- Unchecked: `reads live filesystem per-function proof shard indices in batch; covered by native CLI incremental cache tests`

### `fn_proof_cache_batch_put(keys_buf: bytes, counts: buf, count: int) -> unit`

Records `count` packed `(key_hex, count)` entries into `.terrane/cache/proofs/f<xx>.idx`, reading
and rewriting each touched shard at most once with bounded `1,024 -> 512` rollover.

- Given `0 <= count <= 4096 and count * 64 <= len(keys_buf) and count <= len(counts)`
- Unchecked: `writes live filesystem per-function proof shard indices in batch; covered by native CLI incremental cache tests`

### `cache_touch_and_prune(subdir: bytes, fname: bytes, max_entries: int) -> int`

Appends `fname` to `.terrane/cache/<subdir>/.index` and, whenever entry count exceeds
`max_entries` (`2..=4096`), deletes the oldest half of tracked files and rewrites `.index`.
Returns the number of evicted files (`>= 0`).

- Returns `result >= 0 and ((max_entries < 2 or max_entries > 4096) implies result == 0)`
- Unchecked: `tracks and evicts live filesystem cache entries under .terrane/cache; covered by native CLI integration tests`

### `cache_prune_dir_if_over(subdir: bytes, max_entries: int) -> int`

Scans `.terrane/cache/<subdir>` and, if it contains more than `max_entries` (`2..=4096`) files,
deletes excess files down to `max_entries / 2` to enforce an automatic disk ceiling on caches
written outside `cache_touch_and_prune` (such as `.trno` objects and legacy `.ok` proof files).
Returns the number of deleted files (`>= 0`).

- Returns `result >= 0 and ((max_entries < 2 or max_entries > 4096) implies result == 0)`
- Unchecked: `scans and prunes live filesystem entries under .terrane/cache; covered by native CLI integration tests`

### `clean_workspace_cache(include_all: bool) -> int`

Deletes cached files under `.terrane/cache/{proofs,artifacts,trno,aot}` and `.terrane/out`
(plus `.terrane/bootstrap/{stage0,stage1,stage2,stage3}` and `.terrane/tmp_dbg` when
`include_all` is `true`), while preserving `.terrane/bootstrap/bin` and
`.terrane/spec-strength-baseline.txt`. Returns total removed files (`>= 0`).

- Returns `result >= 0`
- Unchecked: `deletes regenerable files under .terrane/cache and .terrane/out; covered by native CLI test suite`
