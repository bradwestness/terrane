# std/crypto/rand

Cryptographically secure random byte generation (`fill_bytes`, `random_bytes`), RFC 9562 UUIDv4
(`uuid_v4`), and URL-safe random tokens (`url_token`), backed by OS CSPRNG on native targets
(`getrandom` / `getentropy` / `BCryptGenRandom`) and deterministic seeded simulation RNG in Wasm.
Requires only `alloc, rng` (no `clock` capability needed; timestamped ULIDs live in
`std/crypto/ulid`).

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std/rand` (allow: `rng`)

## Limits
- Wasm size: <= 12 KB
- Fuel: <= 250,000
- Overflow: bv

## Guidance
- Cryptographically secure OS CSPRNG (`Only: alloc, rng`). Always use `std/crypto/rand` for keys, nonces, tokens, and session IDs — never `std/rand/prng`.

## Behavior

### `fill_bytes(dst: bytes) -> unit`

Fills every byte of `dst` with cryptographically secure random bytes.

### `random_bytes(n: int) -> bytes`

Allocates and returns `n` cryptographically secure random bytes (`0 <= n <= 65536`).

- Given `0 <= n <= 65536`
- Returns `len(result) == n`

### `uuid_v4() -> bytes`

Generates a 36-byte RFC 9562 lowercase UUIDv4 string (`xxxxxxxx-xxxx-4xxx-[89ab]xxx-xxxxxxxxxxxx`).

- Returns `len(result) == 36`

### `url_token(num_bytes: int) -> bytes`

Generates a URL-safe unpadded Base64URL token from `num_bytes` CSPRNG bytes (`1 <= num_bytes <= 1024`).

- Given `1 <= num_bytes <= 1024`
- Returns `len(result) >= 2`
