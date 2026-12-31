# ext/config/loader

Layered 12-factor application configuration loader (`Only: alloc, fs, io`) implementing
deterministic precedence (`defaults < config.toml < .env < ENV < *_FILE / $CREDENTIALS_DIRECTORY < CLI flags`),
fail-fast startup validation error accumulation, and plaintext-TOML secret guardrails.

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

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Overflow: checked

## Guidance
- Prefer declarative `## Config` in `_plate.trn.v.md` or `config_new` (12-factor order: defaults < TOML < `.env` < ENV < `*_FILE`/`$CREDENTIALS_DIRECTORY` < CLI). Always load passwords/API keys with `config_get_secret` (opaque `Secret`, `[REDACTED]` on display, rejects plaintext TOML by default) and fail fast via `config_is_ok` / `config_error_report`.

## Behavior

### `config_new(cli_args: bytes, env_prefix: bytes) -> ConfigSource`

Creates a layered `ConfigSource` bound to NUL-delimited `cli_args` and optional `env_prefix`
(e.g. `"APP_"`), with plaintext TOML secrets disallowed by default.

### `config_allow_toml_secrets(cfg: ConfigSource, allow: bool) -> unit`

Explicitly opts in (`allow == true`) or out (`allow == false`) of loading secrets from `config.toml`
(intended for local development only).

### `config_load_toml_str(cfg: ConfigSource, src: bytes) -> bool`

Parses TOML configuration text `src` into `cfg`, recording a fail-fast validation error if parsing
fails.

### `config_load_toml_file(cfg: ConfigSource, path: bytes, required: bool) -> bool`

Reads and parses a TOML configuration file at `path`. If absent, returns `true` when `required` is
`false`, or records a validation error and returns `false` when `required` is `true`.

### `config_load_dotenv_str(cfg: ConfigSource, src: bytes) -> bool`

Parses `.env` content `src` into `cfg`.

### `config_load_dotenv_file(cfg: ConfigSource, path: bytes) -> bool`

Reads and parses an optional `.env` file at `path` if it exists.

### `config_get_str(cfg: ConfigSource, key: bytes, env_key: bytes, flag: bytes, default_val: bytes) -> bytes`

Resolves a string setting using precedence `CLI --flag > ENV > .env > config.toml > default_val`.

### `config_get_str_required(cfg: ConfigSource, key: bytes, env_key: bytes, flag: bytes) -> bytes`

Resolves a required non-empty string setting, recording a fail-fast error in `cfg` if missing or empty.

### `config_get_int(cfg: ConfigSource, key: bytes, env_key: bytes, flag: bytes, default_val: int, min_val: int, max_val: int) -> int`

Resolves a bounded integer setting (`CLI > ENV > .env > config.toml > default_val`), validating
`min_val <= value <= max_val` and recording a fail-fast error on invalid syntax or out-of-range
values (clamping the fallback into `[min_val, max_val]`).

- Given `min_val <= default_val and default_val <= max_val`
- Returns `min_val <= result <= max_val`

### `config_get_bool(cfg: ConfigSource, key: bytes, env_key: bytes, flag: bytes, default_val: bool) -> bool`

Resolves a boolean setting (`CLI --flag > ENV > .env > config.toml > default_val`), accepting
`true`/`1`/`yes`/`on` and `false`/`0`/`no`/`off` (case-insensitive) and recording a validation error
for unrecognized values.

### `config_get_secret(cfg: ConfigSource, key: bytes, env_key: bytes, cred_name: bytes, required: bool) -> ext/config/secret::Secret`

Loads an opaque `Secret` using precedence `$<ENV>_FILE > $CREDENTIALS_DIRECTORY/<cred_name> > $<ENV> > .env[<env_key>]`.
Refuses plaintext `config.toml` values by default (recording a security validation error when `key`
appears in `config.toml` and `allow_toml_secrets` is `false`), and records a validation error when
`required` is `true` and no non-empty secret was supplied.

### `config_is_ok(cfg: ConfigSource) -> bool`

Returns `true` iff zero configuration validation errors have been recorded.

### `config_error_count(cfg: ConfigSource) -> int`

Returns the number of accumulated startup configuration validation errors.

- Returns `result >= 0`

### `config_error_report(cfg: ConfigSource) -> bytes`

Returns the human-readable newline-delimited startup validation report of all accumulated errors.

### `config_get_duration_ms(cfg: ConfigSource, key: bytes, env_key: bytes, flag: bytes, default_ms: int, min_ms: int, max_ms: int) -> int`

Resolves a human-friendly duration setting (`"30s"`, `"5m"`, `"250ms"`) across
`CLI > ENV > .env > config.toml > default_ms`, validates `min_ms <= value <= max_ms`, and records
a fail-fast error on invalid syntax or out-of-range values.

- Given `min_ms <= default_ms and default_ms <= max_ms`
- Returns `min_ms <= result <= max_ms`

### `config_get_byte_size(cfg: ConfigSource, key: bytes, env_key: bytes, flag: bytes, default_bytes: int, min_bytes: int, max_bytes: int) -> int`

Resolves a human-friendly byte-size setting (`"16MB"`, `"4KiB"`, `"1GiB"`) across
`CLI > ENV > .env > config.toml > default_bytes`, validates `min_bytes <= value <= max_bytes`, and
records a fail-fast error on invalid syntax or out-of-range values.

- Given `min_bytes <= default_bytes and default_bytes <= max_bytes`
- Returns `min_bytes <= result <= max_bytes`

### `config_get_http_url(cfg: ConfigSource, key: bytes, env_key: bytes, flag: bytes, default_url: bytes, required: bool) -> bytes`

Resolves an HTTP/HTTPS URL setting across `CLI > ENV > .env > config.toml > default_url`,
validating via `ext/config/parse::is_valid_http_url` and recording a fail-fast error when invalid
or missing (`required == true`).

- Unchecked: `resolves layered config string and validates HTTP/HTTPS URL`
