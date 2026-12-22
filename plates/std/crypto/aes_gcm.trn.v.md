# std/crypto/aes_gcm

FIPS 197 AES-128 & AES-256 block ciphers (`aes128_encrypt_block`, `aes256_encrypt_block`) and
NIST SP 800-38D AES-128-GCM & AES-256-GCM authenticated encryption (`aes128_gcm_seal`,
`aes128_gcm_open`, `aes256_gcm_seal`, `aes256_gcm_open`) with 12-byte IV, branchless table-free
GF(2^8) algebraic S-box, branchless GHASH in GF(2^128), constant-time tag verification, and
Z3-proved bounds safety.

> **Experimental:** Unaudited pure-Terrane cryptography. Do not rely on it for high-assurance
> production security until an independent external audit is completed.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 24 KB
- Fuel: <= 500,000
- Overflow: bv

## Behavior

### `aes128_encrypt_block(key: bytes, block: bytes) -> bytes`

Encrypts a single 16-byte plaintext `block` with a 16-byte `key` using FIPS 197 AES-128.

- Given `len(key) == 16 and len(block) == 16`
- Returns `len(result) == 16`

### `aes128_gcm_seal(key: bytes, nonce: bytes, aad: bytes, plaintext: bytes) -> bytes`

Encrypts and authenticates `plaintext` with associated data `aad` under 16-byte `key` and 12-byte
`nonce`, returning `ciphertext || tag` (`len(plaintext) + 16` bytes).

- Given `len(key) == 16 and len(nonce) == 12 and len(plaintext) <= 33554432`
- Returns `len(result) == len(plaintext) + 16`

### `aes128_gcm_open(key: bytes, nonce: bytes, aad: bytes, ciphertext_and_tag: bytes) -> AesGcmOpen`

Verifies the 16-byte GHASH authentication tag in constant time and decrypts `ciphertext_and_tag`
under 16-byte `key`, 12-byte `nonce`, and associated data `aad`. Returns
`AesGcmOpen { ok: false, plaintext: "" }` on authentication failure or truncated input.

- Given `len(key) == 16 and len(nonce) == 12`

### `aes256_encrypt_block(key: bytes, block: bytes) -> bytes`

Encrypts a single 16-byte plaintext `block` with a 32-byte `key` using FIPS 197 AES-256.

- Given `len(key) == 32 and len(block) == 16`
- Returns `len(result) == 16`

### `aes256_gcm_seal(key: bytes, nonce: bytes, aad: bytes, plaintext: bytes) -> bytes`

Encrypts and authenticates `plaintext` with associated data `aad` under 32-byte `key` and 12-byte
`nonce`, returning `ciphertext || tag` (`len(plaintext) + 16` bytes).

- Given `len(key) == 32 and len(nonce) == 12 and len(plaintext) <= 33554432`
- Returns `len(result) == len(plaintext) + 16`

### `aes256_gcm_open(key: bytes, nonce: bytes, aad: bytes, ciphertext_and_tag: bytes) -> AesGcmOpen`

Verifies the 16-byte GHASH authentication tag in constant time and decrypts `ciphertext_and_tag`
under 32-byte `key`, 12-byte `nonce`, and associated data `aad`. Returns
`AesGcmOpen { ok: false, plaintext: "" }` on authentication failure or truncated input.

- Given `len(key) == 32 and len(nonce) == 12`
