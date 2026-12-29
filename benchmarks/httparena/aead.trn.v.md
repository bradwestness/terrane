# httparena/aead

Zero-allocation RFC 8439 / RFC 8446 in-place ChaCha20-Poly1305 TLS 1.3 record encryption and
decryption for `benchmarks/httparena`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Overflow: checked

## Behavior

### `aead_scratch_empty() -> AeadScratch`
Returns an empty zero-byte `AeadScratch` placeholder for non-TLS workers (zero heap overhead).

- Unchecked: `returns an empty AeadScratch placeholder`

### `aead_scratch_new() -> AeadScratch`
Allocates reusable per-worker scratch buffers (including a 17,000-byte `io_buf`) for
zero-allocation ChaCha20-Poly1305 TLS 1.3 record encryption and decryption.

- Unchecked: `returns an opaque AeadScratch struct validated via test_roundtrip_compat`

### `chacha_tls_seal_buf(sc: AeadScratch, key: bytes, key_off: int, iv: bytes, iv_off: int, seq: int, ict: int, pt: bytes, pt_off: int, pt_len: int) -> int`
Encrypts `pt[pt_off..pt_off+pt_len]` with inner content type `ict` into a complete TLS 1.3 record
at `sc.io_buf[0..result]` with zero heap allocations. Returns total wire bytes (`5 + pt_len + 17`)
or `-1` if `sc.io_buf` is too small.

- Given `key_off >= 0 and len(key) >= 32 and key_off <= len(key) - 32 and iv_off >= 0 and len(iv) >= 12 and iv_off <= len(iv) - 12 and pt_off >= 0 and pt_len >= 0 and pt_len <= 16384 and pt_off <= len(pt) and pt_len <= len(pt) - pt_off`
- Returns `result == -1 or (result >= 22 and result <= len(sc.io_buf))`
- Unchecked: `cryptographic AEAD bit-exact equivalence with std/crypto/chacha20 is tested by test_roundtrip_compat`

### `chacha_tls_open_buf(sc: AeadScratch, key: bytes, key_off: int, iv: bytes, iv_off: int, seq: int, rec: bytes, roff: int, rlen: int) -> int`
Verifies the Poly1305 tag in constant time and decrypts a TLS 1.3 record at `rec[roff..roff+5+rlen]`
into `sc.io_buf[0..pt_len]` with zero heap allocations, stripping trailing RFC 8446 zero padding.
Returns `(ict << 24) | pt_len` on success or `-1` on authentication/framing failure.

- Given `key_off >= 0 and len(key) >= 32 and key_off <= len(key) - 32 and iv_off >= 0 and len(iv) >= 12 and iv_off <= len(iv) - 12 and roff >= 0 and rlen >= 0 and rlen <= 16645 and roff <= len(rec) and 5 + rlen <= len(rec) - roff`
- Unchecked: `cryptographic AEAD authentication and decryption are verified by test_roundtrip_compat`

### `x25519_pubkey_fast(scalar: bytes) -> bytes`
Computes the 32-byte RFC 7748 X25519 public key for `scalar` using reusable scratch buffers (~2 KiB
total allocation instead of ~760 KiB).

- Given `len(scalar) == 32`
- Returns `len(result) == 32`
- Unchecked: `cryptographic equivalence with std/crypto/x25519 is verified by test_x25519_compat`

### `x25519_dh_fast(scalar: bytes, peer_pub: bytes) -> bytes`
Computes the 32-byte RFC 7748 X25519 shared secret (or empty bytes on low-order all-zero output)
using reusable scratch buffers.

- Given `len(scalar) == 32 and len(peer_pub) == 32`
- Returns `len(result) == 0 or len(result) == 32`
- Unchecked: `cryptographic equivalence with std/crypto/x25519 is verified by test_x25519_compat`

### `test_x25519_compat(seed: int) -> int`
Cross-checks `x25519_pubkey_fast` and `x25519_dh_fast` byte-for-byte against `std/crypto/x25519`.

| seed | returns |
| --- | --- |
| 0 | 1 |

### `test_roundtrip_compat(seed: int) -> int`
Seals a TLS 1.3 application record with `chacha_tls_seal_into`, cross-checks every ciphertext and
tag byte against `std/crypto/chacha20::chacha20_poly1305_seal`, decrypts with `chacha_tls_open_into`,
and verifies tampered ciphertext is rejected (`-1`).

| seed | returns |
| --- | --- |
| 0 | 1 |
