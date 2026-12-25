# std/crypto/chacha20

RFC 8439 ChaCha20 stream cipher (`chacha20_block`), Poly1305 one-time authenticator (`poly1305_mac`),
and ChaCha20-Poly1305 AEAD (`chacha20_poly1305_seal`, `chacha20_poly1305_open`) with constant-time
tag verification and Z3-proved memory safety.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 20 KB
- Fuel: <= 500,000
- Overflow: bv

## Guidance
- RFC 8439 ChaCha20-Poly1305 AEAD; for encrypted web cookies prefer `ext/auth/session` (HKDF + key rotation + cookie-name AAD binding) instead of calling raw AEAD directly.

## Behavior

### `chacha20_block(key: bytes, counter: int, nonce: bytes) -> bytes`

Computes a single 64-byte RFC 8439 ChaCha20 keystream block for 32-byte `key`, 32-bit `counter`,
and 12-byte `nonce`.

- Given `len(key) == 32 and len(nonce) == 12`
- Returns `len(result) == 64`

### `poly1305_mac(otk: bytes, msg: bytes) -> bytes`

Computes the 16-byte RFC 8439 Poly1305 MAC of `msg` using the 32-byte one-time key `otk`.

- Given `len(otk) == 32`
- Returns `len(result) == 16`

### `chacha20_poly1305_seal(key: bytes, nonce: bytes, aad: bytes, plaintext: bytes) -> bytes`

Encrypts and authenticates `plaintext` with associated data `aad` under 32-byte `key` and 12-byte
`nonce`, returning `ciphertext || tag` (`len(plaintext) + 16` bytes).

- Given `len(key) == 32 and len(nonce) == 12 and len(plaintext) <= 33554432`
- Returns `len(result) == len(plaintext) + 16`

### `chacha20_poly1305_open(key: bytes, nonce: bytes, aad: bytes, ciphertext_and_tag: bytes) -> AeadOpen`

Verifies the 16-byte Poly1305 tag in constant time and decrypts `ciphertext_and_tag` under 32-byte
`key`, 12-byte `nonce`, and associated data `aad`. Returns `AeadOpen { ok: false, plaintext: "" }`
whenever authentication fails or `len(ciphertext_and_tag) < 16`.

- Given `len(key) == 32 and len(nonce) == 12`
