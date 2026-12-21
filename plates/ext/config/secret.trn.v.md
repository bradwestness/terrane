# ext/config/secret

Opaque `Secret` value wrapper (`Only: alloc`) enforcing mechanical secret hygiene: always
redacts to `"[REDACTED]"`, performs constant-time equality and Bearer token verification without
exposing raw bytes, requires explicit auditable `secret_expose`, and supports `secret_zeroize`
on application shutdown.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/http` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `secret_new(raw: bytes) -> Secret`

Wraps a defensive copy of `raw` in an opaque `Secret`.

### `secret_empty() -> Secret`

Constructs an empty `Secret`.

### `secret_is_empty(s: Secret) -> bool`

Returns `true` if `s` has been zeroized or contains zero bytes.

### `secret_len(s: Secret) -> int`

Returns the byte length of `s` (`0` when zeroized).

- Returns `result >= 0`

### `secret_redacted(s: Secret) -> bytes`

Always returns `"[REDACTED]"` regardless of the underlying secret contents.

- Returns `len(result) == 10`

### `secret_eq_bytes(s: Secret, candidate: bytes) -> bool`

Performs constant-time comparison of `s` against `candidate`, returning `false` when `s` is
empty or zeroized.

### `secret_eq(a: Secret, b: Secret) -> bool`

Performs constant-time comparison between two `Secret` values, returning `false` if either is
empty or zeroized.

### `secret_check_bearer(req_headers: bytes, expected: Secret) -> bool`

Extracts the `Authorization: Bearer <token>` header from `req_headers` and verifies it against
`expected` in constant time without exposing `expected` to the caller.

### `secret_expose(s: Secret) -> bytes`

Explicit, auditable escape hatch returning a defensive copy of the underlying bytes (or `""` if
zeroized).

### `secret_zeroize(s: Secret) -> unit`

Overwrites every byte of `s`'s internal buffer with `0` and marks `s` as zeroized.

### `secret_redacted_demo(raw: bytes) -> bytes`

Wraps `raw` in a `Secret` and returns `secret_redacted`.

| raw | returns |
| --- | --- |
| "sk_live_123456" | "[REDACTED]" |
| "" | "[REDACTED]" |
