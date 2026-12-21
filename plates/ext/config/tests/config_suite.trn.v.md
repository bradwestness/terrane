# ext/config/tests/config_suite

Native unit tests for `ext/config/secret` and `ext/config/dotenv` covering opaque redaction,
constant-time Bearer auth, explicit zeroization, and `.env` parsing.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/config` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Tests

### `test_secret_hygiene() -> bool`

Verifies opaque `Secret` redaction, constant-time equality, Bearer auth verification, defensive
copy exposure, and zeroization.

### `test_dotenv_parsing() -> bool`

Verifies `.env` comments, `export` prefixes, quoted escapes, and overwrite semantics.
