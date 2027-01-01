# ext/auth/jwt

RFC 7519 / 7515 / 7517 JWT, JWS, and JWKS signing and verification supporting `HS256`, `EdDSA`
(Ed25519), `ES256` (ECDSA P-256), and `RS256` (RSASSA-PKCS1-v1_5 SHA-256). Strictly rejects
`alg: "none"`, algorithm confusion, malformed Base64URL/JSON, expired (`exp`), not-yet-valid
(`nbf`), mismatched issuer (`iss`), and mismatched audience (`aud`, supporting both string and
JSON array values).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)

## Constants
- `JWT_OK = 0`
- `JWT_ERR_FORMAT = 1`
- `JWT_ERR_ALG = 2`
- `JWT_ERR_SIG = 3`
- `JWT_ERR_EXPIRED = 4`
- `JWT_ERR_NOT_BEFORE = 5`
- `JWT_ERR_ISS = 6`
- `JWT_ERR_AUD = 7`
- `JWT_ERR_KEY = 8`

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` JWT signing (`HS256`, `EdDSA`) and verification (`HS256`, `EdDSA`, `ES256`, `RS256`, `JWKS`). Pass `std/time/clock::now_sec()` as `now_sec`; keep token verification in pure business-logic terranes without network permissions.

## Behavior

### `jwt_sign_hs256(header_json: bytes, payload_json: bytes, secret: bytes) -> bytes`

Signs a compact JWS (`<b64url(header)>.<b64url(payload)>.<b64url(mac)>`) using HMAC-SHA256.
Uses `{"alg":"HS256","typ":"JWT"}` when `header_json` is empty.

### `jwt_sign_eddsa(header_json: bytes, payload_json: bytes, seed32: bytes) -> bytes`

Signs a compact JWS using RFC 8032 Ed25519 (`EdDSA`) with 32-byte private `seed32`. Uses
`{"alg":"EdDSA","typ":"JWT"}` when `header_json` is empty.

- Given `len(seed32) == 32`

### `jwt_verify_hs256(token: bytes, secret: bytes, expected_iss: bytes, expected_aud: bytes, now_sec: int, leeway_sec: int) -> JwtResult`

Verifies an `HS256` JWT signature in constant time and validates registered claims (`exp`, `nbf`,
`iss`, `aud`). Passing empty `expected_iss` or `expected_aud` skips that check.

### `jwt_verify_eddsa(token: bytes, pubkey32: bytes, expected_iss: bytes, expected_aud: bytes, now_sec: int, leeway_sec: int) -> JwtResult`

Verifies an `EdDSA` JWT against a 32-byte Ed25519 public key and validates registered claims.

### `jwt_verify_es256(token: bytes, pubkey_xy: bytes, expected_iss: bytes, expected_aud: bytes, now_sec: int, leeway_sec: int) -> JwtResult`

Verifies an `ES256` JWT against a 64-byte (`X || Y`) or 65-byte (`0x04 || X || Y`) P-256 public
key and validates registered claims.

### `jwt_verify_rs256(token: bytes, mod_n: bytes, exp_e: bytes, expected_iss: bytes, expected_aud: bytes, now_sec: int, leeway_sec: int) -> JwtResult`

Verifies an `RS256` JWT against big-endian RSA public key `(mod_n, exp_e)` and validates
registered claims.

### `jwt_verify_jwks(token: bytes, jwks_json: bytes, expected_iss: bytes, expected_aud: bytes, now_sec: int, leeway_sec: int) -> JwtResult`

Parses the JWT header (`alg`, optional `kid`, rejecting unsupported RFC 7515 `"crit"` extensions and
non-string `"kid"` values), locates the matching asymmetric signing key (`use == "sig"` / `key_ops`
including `"verify"`, RSA modulus >= 2048 bits) in an RFC 7517 JWKS JSON document (`{"keys":[...]}`
supporting `OKP/Ed25519`, `EC/P-256`, and `RSA` keys), verifies the signature, and validates
registered claims (`exp` strictly in the future, `nbf`, `iss`, `aud`). Rejects `alg: "none"` and
symmetric `HS*` keys in JWKS verification to prevent key-confusion attacks.
