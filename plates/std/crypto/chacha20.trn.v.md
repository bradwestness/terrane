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

### `aead_scratch_empty() -> AeadScratch`

Returns a zero-sized `AeadScratch` placeholder (for non-TLS workers that do not allocate AEAD scratch buffers).

- Returns `len(result.io_buf) == 0`

### `aead_scratch_new() -> AeadScratch`

Allocates reusable scratch buffers (including a 17,000-byte `io_buf`) for zero-allocation RFC 8439 / RFC 8446 ChaCha20-Poly1305 TLS 1.3 record encryption and decryption.

- Returns `len(result.io_buf) == 17000`

### `chacha_tls_seal_buf(sc: AeadScratch, key: bytes, key_off: int, iv: bytes, iv_off: int, seq: int, ict: int, pt: bytes, pt_off: int, pt_len: int) -> int`

Encrypts `pt[pt_off..pt_off+pt_len]` with RFC 8446 inner content type `ict` into a complete TLS 1.3 application record (5-byte header + ciphertext + 16-byte Poly1305 tag) at `sc.io_buf[0..result]` with zero heap allocations. Returns total wire bytes (`5 + pt_len + 17`) or `-1` if `sc.io_buf` is too small.

- Given `key_off >= 0 and len(key) >= 32 and key_off <= len(key) - 32 and iv_off >= 0 and len(iv) >= 12 and iv_off <= len(iv) - 12 and pt_off >= 0 and pt_len >= 0 and pt_len <= 16384 and pt_off <= len(pt) and pt_len <= len(pt) - pt_off`
- Returns `result == -1 or (result >= 22 and result <= len(sc.io_buf))`

### `chacha_tls_open_buf(sc: AeadScratch, key: bytes, key_off: int, iv: bytes, iv_off: int, seq: int, rec: bytes, roff: int, rlen: int) -> int`

Verifies the 16-byte Poly1305 tag in constant time and decrypts a TLS 1.3 record at `rec[roff..roff+5+rlen]` into `sc.io_buf[0..pt_len]` with zero heap allocations, stripping trailing RFC 8446 zero padding. Returns `(ict << 24) | pt_len` on success or `-1` on authentication or framing failure.

- Given `key_off >= 0 and len(key) >= 32 and key_off <= len(key) - 32 and iv_off >= 0 and len(iv) >= 12 and iv_off <= len(iv) - 12 and roff >= 0 and rlen >= 0 and rlen <= 16645 and roff <= len(rec) and 5 + rlen <= len(rec) - roff`
- When `rlen < 17`, returns `result == -1`
- Returns `result == -1 or result >= 0`

### `chacha_aead_seal_inplace(sc: AeadScratch, key: bytes, key_off: int, iv: bytes, iv_off: int, seq: int, aad_len: int, pt_len: int) -> int`

Encrypts `sc.io_buf[aad_len..aad_len+pt_len]` in place under ChaCha20-Poly1305 with nonce `iv ^ seq` and associated data `sc.io_buf[0..aad_len]`, appends the 16-byte Poly1305 tag at `sc.io_buf[aad_len+pt_len..+16]`, and returns total length (`aad_len + pt_len + 16`) or `-1` on bounds failure — zero heap allocations.

- Given `key_off >= 0 and len(key) >= 32 and key_off <= len(key) - 32 and iv_off >= 0 and len(iv) >= 12 and iv_off <= len(iv) - 12 and aad_len >= 0 and aad_len <= 64 and pt_len >= 0 and pt_len <= 16384`
- Returns `result == -1 or (result >= 16 and result <= len(sc.io_buf))`

### `chacha_aead_open_inplace(sc: AeadScratch, key: bytes, key_off: int, iv: bytes, iv_off: int, seq: int, aad_len: int, ct_len: int) -> int`

Verifies the 16-byte Poly1305 tag at `sc.io_buf[aad_len+ct_len-16..+16]` in constant time over associated data `sc.io_buf[0..aad_len]` and ciphertext `sc.io_buf[aad_len..aad_len+ct_len-16]`, decrypts the plaintext in place at `sc.io_buf[aad_len..aad_len+ct_len-16]`, and returns `ct_len - 16` or `-1` on authentication/bounds failure — zero heap allocations.

- Given `key_off >= 0 and len(key) >= 32 and key_off <= len(key) - 32 and iv_off >= 0 and len(iv) >= 12 and iv_off <= len(iv) - 12 and aad_len >= 0 and aad_len <= 64 and ct_len >= 0 and ct_len <= 16645`
- When `ct_len < 16`, returns `result == -1`
- Returns `result == -1 or result >= 0`

### `chacha_hp_mask_buf(sc: AeadScratch, hp_key: bytes, hp_off: int, pkt: bytes, sample_off: int) -> bool`

Computes the RFC 9001 ChaCha20 QUIC header-protection mask for the 16-byte sample at `pkt[sample_off..sample_off+16]` into `sc.ks[0..5]` with zero heap allocations.

- Given `hp_off >= 0 and len(hp_key) >= 32 and hp_off <= len(hp_key) - 32 and sample_off >= 0 and len(pkt) >= 16 and sample_off <= len(pkt) - 16`
- Returns `result == (len(sc.init) >= 16 and len(sc.st) >= 16 and len(sc.ks) >= 64 and len(sc.nonce) >= 12)`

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
