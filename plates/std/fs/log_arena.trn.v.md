# std/fs/log_arena

Z3-verified 4 KB-aligned user-space frame coalescing arena (`LogArena`), Castagnoli CRC-32C
integrity checksums, block-boundary padding (`"TLAP"` / `"TLAS"`), and hole-tolerant
crash-recovery watermark scanner (`scan_log_recovery`) for lock-free direct/async storage
pipelines.

On-disk `"TLA1"` frame layout (8-byte aligned inside 4 KB-aligned flush batches):
- `[0..4]`: magic (`"TLA1"` data frame, `"TLAP"` checksummed block padding, `"TLAS"` 8/16 B tail skip)
- `[4..8]`: Castagnoli CRC-32C (`0x82F63B78`) over `[stream_id, payload_len, seq_no, payload]`
- `[8..12]`: `stream_id` (`u32_le`, `0..=2147483647`)
- `[12..16]`: `payload_len` (`u32_le`)
- `[16..24]`: `seq_no` (`i64_le`, `>= 0`)
- `[24..24+payload_len]`: raw payload bytes, followed by `0..7` zero bytes to 8-byte alignment.

## Constants
- `BLOCK_SIZE = 4096`
- `FRAME_HEADER_SIZE = 24`
- `FRAME_ALIGN = 8`
- `MAX_ARENA_BLOCKS = 256`
- `MAX_ARENA_BYTES = 1048576`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Topology
```mermaid
flowchart LR
    log_arena["std/fs/log_arena"] -->|pure| std_core["std/core"]
```

## Limits
- Wasm size: <= 12 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Invariants
- `LogArena`: `len(data) == cap and 4096 <= cap <= 1048576 and cap % 4096 == 0 and 0 <= used <= cap and used % 8 == 0 and frames >= 0`

## Guidance
- Append-only crash-safe log arena; for key-value persistence prefer `ext/storage/wal_kv` (CRC-32C + torn-tail recovery) or `ext/sqlite`.

## Behavior

### `align_up_8(n: int) -> int`

Rounds `n` (`0 <= n <= MAX_ARENA_BYTES`) up to the nearest multiple of 8 bytes.

- Given `0 <= n <= MAX_ARENA_BYTES`
- Returns `result >= n and result % 8 == 0 and result <= n + 7`

| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 8 |
| 8 | 8 |
| 25 | 32 |
| 4096 | 4096 |

### `align_up_4k(n: int) -> int`

Rounds `n` (`0 <= n <= MAX_ARENA_BYTES`) up to the nearest 4096-byte (`O_DIRECT`) storage block boundary.

- Given `0 <= n <= MAX_ARENA_BYTES`
- Returns `result >= n and result % 4096 == 0 and result <= n + 4095`

| n | returns |
| --- | --- |
| 0 | 0 |
| 1 | 4096 |
| 4096 | 4096 |
| 4097 | 8192 |

### `is_aligned_4k(n: int) -> bool`

Returns `true` iff `n >= 0` and `n % 4096 == 0`.

| n | returns |
| --- | --- |
| 0 | true |
| 4096 | true |
| 8192 | true |
| 4095 | false |
| -4096 | false |

### `frame_wire_size(payload_len: int) -> int`

Returns the 8-byte aligned on-disk size (`align_up_8(24 + payload_len)`) of a `"TLA1"` frame carrying `payload_len` bytes.

- Given `0 <= payload_len <= 1048552`
- Returns `result >= payload_len + 24 and result % 8 == 0 and result <= MAX_ARENA_BYTES`

| payload_len | returns |
| --- | --- |
| 0 | 24 |
| 1 | 32 |
| 8 | 32 |
| 9 | 40 |

### `crc32c_slice(src: bytes, off: int, length: int) -> int`

Computes the standard Castagnoli CRC-32C checksum (`0x82F63B78`, initial/final XOR `0xFFFFFFFF`) over `src[off..off+length]`, returning an unsigned 32-bit integer (`0..=4294967295`).

- Given `0 <= off <= len(src) and 0 <= length <= len(src) - off`
- Returns `0 <= result <= 4294967295`

| src | off | length | returns |
| --- | --- | --- | --- |
| "" | 0 | 0 | 0 |
| "123456789" | 0 | 9 | 3808858755 |
| "xx123456789yy" | 2 | 9 | 3808858755 |

#### Fuzz (25 runs, `s`: bytes(0..=64))
- `crc32c_slice(s, 0, len(s)) == crc32c_slice(s, 0, len(s))`
- `0 <= crc32c_slice(s, 0, len(s)) <= 4294967295`

### `arena_new(blocks: int) -> LogArena`

Allocates a zero-initialized `LogArena` sized to `clamp(blocks, 1, 256) * 4096` bytes.

### `arena_remaining(a: LogArena) -> int`

Returns the remaining free bytes (`a.cap - a.used`) available in `a` (`0` if `a.sealed`).

- Returns `0 <= result <= MAX_ARENA_BYTES`

### `arena_can_fit(a: LogArena, payload_len: int) -> bool`

Returns `true` iff `a` is unsealed, `0 <= payload_len <= 1048552`, and `frame_wire_size(payload_len) <= a.cap - a.used`.

### `arena_append(a: LogArena, stream_id: int, seq_no: int, payload: bytes) -> bool`

Coalesces one `"TLA1"` frame (`stream_id >= 0`, `seq_no >= 0`, `payload`) with its Castagnoli CRC-32C checksum and 8-byte alignment padding directly into `a.data` with zero heap allocation. Returns `false` without mutating `a` if sealed, invalid arguments, or insufficient capacity.

### `arena_seal_aligned(a: LogArena) -> int`

Pads `a.used` up to the next 4096-byte (`O_DIRECT`) storage block boundary using a checksummed `"TLAP"` padding frame (when remaining block bytes `>= 24`) or an explicit `"TLAS"` skip marker (when `8` or `16` bytes remain), marks `a.sealed = true`, and returns the exact 4 KB-aligned flush length (`0 <= result <= a.cap`, `result % 4096 == 0`).

- Returns `0 <= result <= MAX_ARENA_BYTES and result % 4096 == 0`

### `arena_flush_bytes(a: LogArena) -> bytes`

Returns a tightly copied byte slice containing the sealed 4 KB-aligned batch (`a.data[0..a.used]`), or empty bytes if unsealed or empty. Safe to retain across `arena_reset(a)`.

- Returns `len(result) % 4096 == 0`

### `arena_as_view(a: LogArena) -> bytes`

Returns a zero-copy `subslice_bytes` view directly over the sealed 4 KB-aligned DMA buffer (`a.data[0..a.used]`), or empty bytes if unsealed or empty. Ideal for direct `O_DIRECT` / `pwritev` / `io_uring` submission before calling `arena_reset(a)`.

- Returns `len(result) % 4096 == 0`

### `arena_reset(a: LogArena) -> unit`

Resets `a.used = 0`, `a.frames = 0`, and `a.sealed = false` so the pre-allocated arena buffer can be reused immediately for the next batch with zero allocations.

### `read_frame_at(buf: bytes, off: int) -> LogFrame`

Decodes and CRC-32C-verifies one `"TLA1"`, `"TLAP"`, or `"TLAS"` frame at 8-byte aligned offset `off` in `buf`, returning `LogFrame { ok, is_data, next_off, stream_id, seq_no, payload }`.

### `scan_log_recovery(log: bytes) -> RecoveryReport`

Scans a 4 KB-aligned storage log image for crash & stall recovery, returning
`RecoveryReport { committed_watermark, valid_frames_before_hole, total_valid_frames, hole_blocks, corrupt_blocks, last_valid_end }`.
Advances `committed_watermark` strictly across contiguous valid blocks from offset `0`, detects
uninitialized zero-filled holes (from stalled/crashed lock-free offset reservations) vs corrupt/torn
blocks (bad magic/CRC), distinguishes mid-file holes from trailing pre-allocated `fallocate` zero
space, and still recovers valid blocks written past a hole.
