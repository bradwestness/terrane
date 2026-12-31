# ext/config

Capability-tiered, Z3-verified application configuration and secret hygiene library:
- `ext/config/secret` (`Only: alloc`) — opaque `Secret` type that always renders `"[REDACTED]"`,
  constant-time equality & Bearer auth verification, explicit `secret_expose`, and `secret_zeroize`
- `ext/config/dotenv` (`Only: alloc`) — `.env` parser supporting comments, `export`, and quoted strings
- `ext/config/parse` (`Only: alloc`) — human-friendly duration (`"30s"`, `"5m"`), byte-size
  (`"16MB"`, `"4KiB"`), HTTP/HTTPS URL validators, and redacted startup config source tables
- `ext/config/loader` (`Only: alloc, fs, io`) — layered 12-factor configuration loader
  (`defaults < config.toml < .env < ENV < *_FILE / $CREDENTIALS_DIRECTORY < CLI flags`) with
  fail-fast validation, duration/byte-size/URL getters, and plaintext-TOML secret guardrails

## Permissions
- Only: `alloc, fs, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/toml` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/io` (allow: `alloc, io`)
- `ext/http` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
