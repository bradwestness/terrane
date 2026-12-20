# cli/component/caps

Canonical WIT host capability import catalog mapping all 34 Terrane Core `env::<op>` capability
imports (`io`, `clock`, `rng`, `async`/`chan`, `fs`, `http`, `db`, `net`) to WIT kebab-case names,
memory requirements, and typed signatures.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `lookup_cap_by_core(core_name: bytes) -> int`

Returns the capability catalog ID (`0..=33`) for Terrane Core import `env::<core_name>`, or `-1` if unknown.

- Given `len(core_name) <= 256`
- Returns `-1 <= result <= 33`

| core_name | returns |
| --- | --- |
| "io.write_i64" | 0 |
| "io.write_bytes" | 1 |
| "clock.now" | 2 |
| "net.close" | 26 |
| "io.write_err" | 27 |
| "io.read_stdin" | 28 |
| "io.read_line" | 29 |
| "io.is_tty" | 30 |
| "io.env_get" | 31 |
| "clock.sleep_ms" | 32 |
| "fs.rename" | 33 |
| "unknown.op" | -1 |

### `lookup_cap_by_wit(wit_name: bytes) -> int`

Returns the capability catalog ID (`0..=33`) for Canonical WIT import name `wit_name`, or `-1` if unknown.

- Given `len(wit_name) <= 256`
- Returns `-1 <= result <= 33`

| wit_name | returns |
| --- | --- |
| "io-write-i64" | 0 |
| "io-write-bytes" | 1 |
| "clock-now" | 2 |
| "net-close" | 26 |
| "io-write-err" | 27 |
| "io-read-stdin" | 28 |
| "io-read-line" | 29 |
| "io-is-tty" | 30 |
| "io-env-get" | 31 |
| "clock-sleep-ms" | 32 |
| "fs-rename" | 33 |
| "unknown-op" | -1 |

### `cap_core_name(id: int) -> bytes`

Returns the Terrane Core `env::<op>` import name for capability ID `id`.

- Given `0 <= id <= 33`
- Returns `len(result) >= 1`

### `cap_wit_name(id: int) -> bytes`

Returns the Canonical WIT kebab-case import name for capability ID `id`.

- Given `0 <= id <= 33`
- Returns `len(result) >= 1`

### `cap_needs_memory(id: int) -> bool`

Returns `true` iff lowering capability `id` requires guest `memory` and `cabi_realloc` (i.e. takes or returns `list<u8>`).

- Given `0 <= id <= 33`

| id | returns |
| --- | --- |
| 0 | false |
| 1 | true |
| 2 | false |
| 13 | true |
| 26 | false |
| 27 | true |
| 28 | true |
| 29 | true |
| 30 | false |
| 31 | true |
| 32 | false |
| 33 | true |

### `cap_param_count(id: int) -> int`

Returns the parameter count (`0..=2`) of capability `id`.

- Given `0 <= id <= 33`
- Returns `0 <= result <= 2`

### `cap_param_name(id: int, idx: int) -> bytes`

Returns the WIT parameter name for parameter `idx` of capability `id`.

- Given `0 <= id <= 33 and 0 <= idx <= 1`
- Returns `len(result) >= 1`

### `cap_param_type(id: int, idx: int) -> int`

Returns the primitive type tag (`0=unit, 1=bool, 2=s32, 3=s64, 4=list<u8>`) for parameter `idx` of capability `id`.

- Given `0 <= id <= 33 and 0 <= idx <= 1`
- Returns `0 <= result <= 4`

### `cap_ret_type(id: int) -> int`

Returns the return primitive type tag (`0=unit, 1=bool, 2=s32, 3=s64, 4=list<u8>`) of capability `id`.

- Given `0 <= id <= 33`
- Returns `0 <= result <= 4`
