# std/alloc/blake3

RFC-exact cryptographic BLAKE3-256 hashing (`blake3_digest` returning 32 raw bytes and
`blake3_hex` returning 64 lowercase hexadecimal ASCII bytes) supporting arbitrary-length
multi-chunk Merkle tree inputs with Z3-verified bounds safety.

## Limits
- Fuel: <= 250,000
- Overflow: bv

## Guidance
- Fast cryptographic content hashing (`blake3_hash`, `blake3_hex`); use for content addressing, cache keys, and asset fingerprinting.

## Behavior

### `blake3_digest(data: bytes) -> bytes`

Computes the 32-byte BLAKE3-256 digest of `data`.

- Returns `len(result) == 32`

| data | returns |
| --- | --- |
| "" | b"\xaf\x13\x49\xb9\xf5\xf9\xa1\xa6\xa0\x40\x4d\xea\x36\xdc\xc9\x49\x9b\xcb\x25\xc9\xad\xc1\x12\xb7\xcc\x9a\x93\xca\xe4\x1f\x32\x62" |

### `blake3_hex(data: bytes) -> bytes`

Computes the 64-byte lowercase hexadecimal BLAKE3-256 digest of `data`.

- Returns `len(result) == 64`

| data | returns |
| --- | --- |
| "" | "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" |
| "abc" | "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85" |
| "hello world\n" | "dc5a4edb8240b018124052c330270696f96771a63b45250a5c17d3000e823355" |

#### Fuzz (20 runs, `s`: bytes(0..=128))
- `len(blake3_hex(s)) == 64`
