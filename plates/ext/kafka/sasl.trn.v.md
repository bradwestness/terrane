# ext/kafka/sasl

Pure-Terrane, Z3-verified Apache Kafka SASL authentication mechanisms (`Only: alloc`):
`PLAIN` (RFC 4616), `SCRAM-SHA-256` (RFC 5802 / RFC 7677), `SCRAM-SHA-512` (RFC 7677 with
pure-Terrane RFC 2104 `hmac_sha512` and RFC 2898 `pbkdf2_hmac_sha512` over `std/crypto/sha512`),
and `OAUTHBEARER` (RFC 7628 / KIP-255).

## Constants
- `SASL_NONE = 0`
- `SASL_PLAIN = 1`
- `SASL_SCRAM_SHA256 = 2`
- `SASL_SCRAM_SHA512 = 3`
- `SASL_OAUTHBEARER = 4`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500

## Behavior

### `sasl_mech_name(mech: int) -> bytes`
Returns the IANA/Kafka SASL mechanism name for `mech`, or `""` for `SASL_NONE` / unknown values.

| mech | returns |
| --- | --- |
| 0 | "" |
| 1 | "PLAIN" |
| 2 | "SCRAM-SHA-256" |
| 3 | "SCRAM-SHA-512" |
| 4 | "OAUTHBEARER" |
| 99 | "" |

### `sasl_plain_payload(username: bytes, password: bytes) -> bytes`
Encodes an RFC 4616 SASL `PLAIN` initial client response `"\x00" + username + "\x00" + password`.
- Returns `len(result) >= 2`

| username | password | returns |
| --- | --- | --- |
| "alice" | "secret" | "\x00alice\x00secret" |
| "" | "" | "\x00\x00" |

### `sasl_oauthbearer_payload(token: bytes, authzid: bytes) -> bytes`
Encodes an RFC 7628 / KIP-255 `OAUTHBEARER` client response carrying bearer JWT `token` and
optional `authzid`.
- Returns `len(result) >= 17`

| token | authzid | returns |
| --- | --- | --- |
| "tok123" | "" | "n,,\x01auth=Bearer tok123\x01\x01" |
| "tok123" | "svc=1,a" | "n,a=svc=3D1=2Ca,\x01auth=Bearer tok123\x01\x01" |

### `hmac_sha512(key: bytes, data: bytes) -> bytes`
Computes the 64-byte RFC 2104 / RFC 4231 HMAC-SHA512 authentication code of `data` under `key`.
- Returns `len(result) == 64`

| key | data | returns |
| --- | --- | --- |
| "Jefe" | "what do ya want for nothing?" | b"\x16\x4b\x7a\x7b\xfc\xf8\x19\xe2\xe3\x95\xfb\xe7\x3b\x56\xe0\xa3\x87\xbd\x64\x22\x2e\x83\x1f\xd6\x10\x27\x0c\xd7\xea\x25\x05\x54\x97\x58\xbf\x75\xc0\x5a\x99\x4a\x6d\x03\x4f\x65\xf8\xf0\xe6\xfd\xca\xea\xb1\xa3\x4d\x4a\x6b\x4b\x63\x6e\x07\x0a\x38\xbc\xe7\x37" |

### `pbkdf2_hmac_sha512(password: bytes, salt: bytes, iterations: int) -> bytes`
Derives a 64-byte key using RFC 2898 PBKDF2-HMAC-SHA512 (`1 <= iterations <= 1000000`).
- Given `1 <= iterations <= 1000000`
- Returns `len(result) == 64`

| password | salt | iterations | returns |
| --- | --- | --- | --- |
| "password" | "salt" | 1 | b"\x86\x7f\x70\xcf\x1a\xde\x02\xcf\xf3\x75\x25\x99\xa3\xa5\x3d\xc4\xaf\x34\xc7\xa6\x69\x81\x5a\xe5\xd5\x13\x55\x4e\x1c\x8c\xf2\x52\xc0\x2d\x47\x0a\x28\x5a\x05\x01\xba\xd9\x99\xbf\xe9\x43\xc0\x8f\x05\x02\x35\xd7\xd6\x8b\x1d\xa5\x5e\x63\xf7\x3b\x60\xa5\x7f\xce" |

### `scram_escape_user(username: bytes) -> bytes`
Escapes `=` as `=3D` and `,` as `=2C` per RFC 5802 Section 5.1.

| username | returns |
| --- | --- |
| "alice" | "alice" |
| "a=b,c" | "a=3Db=2Cc" |

### `scram_client_first_bare(username: bytes, nonce: bytes) -> bytes`
Builds the bare RFC 5802 client-first message `"n=" + scram_escape_user(username) + ",r=" + nonce`.

| username | nonce | returns |
| --- | --- | --- |
| "user" | "abc123" | "n=user,r=abc123" |

### `scram_client_first(username: bytes, nonce: bytes) -> bytes`
Builds the GS2-headered RFC 5802 client-first message `"n,,n=" + scram_escape_user(username) + ",r=" + nonce`.

| username | nonce | returns |
| --- | --- | --- |
| "user" | "abc123" | "n,,n=user,r=abc123" |

### `scram_compute_final(is_sha512: bool, password: bytes, client_first_bare: bytes, server_first: bytes) -> KafkaScramFinal`
Validates `server_first` (`r=<full_nonce>,s=<b64_salt>,i=<iters>`), verifies `full_nonce`
starts with the client nonce from `client_first_bare` and `1 <= iters <= 1000000`, and computes
the RFC 5802 / RFC 7677 `client-final-message` and `expected_server_sig_b64` using either
`SCRAM-SHA-256` (`is_sha512 == false`) or `SCRAM-SHA-512` (`is_sha512 == true`).
- When `len(client_first_bare) == 0 or len(server_first) == 0`, returns `not result.ok`

### `kafka_scram_verify_server_final(server_final: bytes, expected_sig_b64: bytes) -> bool`
Extracts `v=<b64_sig>` from `server_final` and verifies it against `expected_sig_b64` in
constant time via `std/crypto/encoding::ct_eq`.

| server_final | expected_sig_b64 | returns |
| --- | --- | --- |
| "v=abc123==" | "abc123==" | true |
| "v=wrong===" | "abc123==" | false |
| "e=invalid-proof" | "abc123==" | false |
| "" | "abc123==" | false |
