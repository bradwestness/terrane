# ext/auth/tests/auth_v1_2_suite

Native test suite for `ext/auth/password`, `ext/auth/totp` (Base32, RFC 6238 TOTP, prefixed hashed
API keys), and `ext/auth/oauth2` one-liner provider presets (Google, GitHub, Microsoft, Discord).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/auth` (allow: `alloc`)

## Tests

### `test_password_argon2id_pbkdf2_and_rehash() -> bool`
Verifies CSPRNG-salted Argon2id and PBKDF2 PHC hashing, constant-time verification, wrong-password rejection, and `auth_password_needs_rehash`.

### `test_totp_rfc6238_apikeys_and_oauth2_presets() -> bool`
Verifies Base32 round-trip, RFC 6238 SHA-1 TOTP test vectors, skew-window verification, `otpauth://` URI generation, prefixed API key generation/hashing/verification, and Google/GitHub/Microsoft/Discord OAuth2 presets.
