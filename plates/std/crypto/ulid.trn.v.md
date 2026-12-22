# std/crypto/ulid

Crockford Base32 Universally Unique Lexicographically Sortable Identifiers (`ulid`, `ulid_at`)
combining a 48-bit millisecond timestamp with 80 bits of OS CSPRNG entropy.

## Permissions
- Only: `alloc, clock, rng`

## Dependencies
- `std/time` (allow: `clock`)
- `std/rand` (allow: `rng`)

## Limits
- Wasm size: <= 8 KB
- Fuel: <= 100,000
- Overflow: bv

## Behavior

### `ulid_at(timestamp_ms: int) -> bytes`

Generates a 26-byte Crockford Base32 ULID for an explicit 48-bit Unix millisecond `timestamp_ms`
plus 80 bits of CSPRNG entropy.

- Returns `len(result) == 26`

### `ulid() -> bytes`

Generates a 26-byte Crockford Base32 ULID using the current `std/time/clock::now_ms()` timestamp
and 80 bits of CSPRNG entropy.

- Returns `len(result) == 26`
