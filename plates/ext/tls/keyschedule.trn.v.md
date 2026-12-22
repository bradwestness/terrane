# ext/tls/keyschedule

RFC 8446 TLS 1.3 SHA-256 key schedule (`hkdf_expand_label`, `derive_secret`, `early_secret`,
`handshake_secret`, `master_secret`, `derive_traffic_keys`, `compute_finished`) and AEAD record
protection (`encrypt_record`, `decrypt_record`) for `TLS_AES_128_GCM_SHA256` (`0x1301`) and
`TLS_CHACHA20_POLY1305_SHA256` (`0x1303`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `hkdf_expand_label(secret: bytes, label: bytes, context: bytes, length: int) -> bytes`

Computes RFC 8446 Section 7.1 `HKDF-Expand-Label(Secret, Label, Context, Length)` using
HKDF-Expand with SHA-256 and the `"tls13 "` label prefix.

- Given `len(secret) == 32 and len(label) <= 240 and len(context) <= 64 and length >= 1 and length <= 64`
- Returns `len(result) == length`

### `derive_secret(secret: bytes, label: bytes, transcript_hash: bytes) -> bytes`

Computes RFC 8446 `Derive-Secret(Secret, Label, Transcript-Hash)` returning a 32-byte secret.

- Given `len(secret) == 32 and len(label) <= 240 and len(transcript_hash) == 32`
- Returns `len(result) == 32`

### `early_secret() -> bytes`

Computes the TLS 1.3 SHA-256 `Early Secret = HKDF-Extract(0^32, 0^32)`.

- Returns `len(result) == 32`

### `handshake_secret(shared_secret: bytes) -> bytes`

Computes `Handshake Secret = HKDF-Extract(Derive-Secret(Early, "derived", SHA256("")), shared_secret)`.

- Given `len(shared_secret) == 32`
- Returns `len(result) == 32`

### `master_secret(hs_secret: bytes) -> bytes`

Computes `Master Secret = HKDF-Extract(Derive-Secret(hs_secret, "derived", SHA256("")), 0^32)`.

- Given `len(hs_secret) == 32`
- Returns `len(result) == 32`

### `derive_traffic_keys(traffic_secret: bytes, cipher_suite: int) -> TrafficKeys`

Derives AEAD `key` (16 bytes for `0x1301` AES-128-GCM, 32 bytes for `0x1303` ChaCha20-Poly1305)
and 12-byte `iv` from a 32-byte TLS 1.3 traffic secret.

- Given `len(traffic_secret) == 32`

### `compute_finished(base_key: bytes, transcript_hash: bytes) -> bytes`

Computes the 32-byte RFC 8446 Section 4.4.4 `Finished` `verify_data = HMAC(finished_key, transcript_hash)`.

- Given `len(base_key) == 32 and len(transcript_hash) == 32`
- Returns `len(result) == 32`

### `encrypt_record(cipher_suite: int, key: bytes, iv: bytes, seq: int, content_type: int, plaintext: bytes) -> bytes`

Encrypts `plaintext` (up to 16384 bytes) with inner `content_type` into a complete TLS 1.3
`TLSCiphertext` wire record (`0x17 0x03 0x03 u16_len || ciphertext || tag16`). Returns empty
bytes on invalid key length, cipher suite, or oversized plaintext.

- Returns `len(result) >= 0`

### `decrypt_record(cipher_suite: int, key: bytes, iv: bytes, seq: int, header5: bytes, body: bytes) -> RecordDecrypt`

Authenticates and decrypts a TLS 1.3 `TLSCiphertext` record using `header5` as AAD, strips
RFC 8446 Section 5.4 inner zero padding, and returns `RecordDecrypt { ok, content_type, plaintext }`.
