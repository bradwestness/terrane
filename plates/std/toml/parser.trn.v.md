# std/toml/parser

Zero-dependency, Z3-verified TOML v1.0 subset parser (`toml_parse`) with O(1) dotted-key lookup
via `std/alloc/str_map::StrMapI64` for strings, integers, booleans, and inline arrays.

## Constants
- `TOML_VAL_STR = 1`
- `TOML_VAL_INT = 2`
- `TOML_VAL_BOOL = 3`
- `TOML_VAL_ARRAY = 4`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` TOML parser; for 12-factor app configuration with `.env`, env vars, `*_FILE`, CLI overrides, and opaque `Secret` handling, prefer `ext/config/loader` or `## Config` in `_plate.trn.v.md`.

## Behavior

### `toml_parse(src: bytes) -> TomlDoc`

Parses TOML text `src` (up to 1 MiB, up to 2,048 entries) into an indexed `TomlDoc`. Supports
`#` comments, `[table]` / `[a.b]` section headers, bare/quoted/dotted keys, basic strings (`"..."`
with `\n`, `\r`, `\t`, `\\`, `\"`, `\b`, `\f`), literal strings (`'...'`), signed decimal/underscore
and `0x` hexadecimal integers, booleans (`true`/`false`), and inline arrays (`[...]`). On syntax
error, sets `ok = false` with 1-based `err_line` and diagnostic `err_msg`.

### `toml_ok(doc: TomlDoc) -> bool`

Returns `true` if `doc` parsed without syntax errors.

### `toml_key_count(doc: TomlDoc) -> int`

Returns the number of parsed key-value entries in `doc`.

- Returns `result >= 0`

### `toml_has_key(doc: TomlDoc, key: bytes) -> bool`

Returns `true` if dotted `key` exists in `doc`.

### `toml_value_kind(doc: TomlDoc, key: bytes) -> int`

Returns `TOML_VAL_STR` (`1`), `TOML_VAL_INT` (`2`), `TOML_VAL_BOOL` (`3`), `TOML_VAL_ARRAY` (`4`),
or `0` when `key` is absent.

- Returns `0 <= result <= 4`

### `toml_get_str(doc: TomlDoc, key: bytes, fallback: bytes) -> bytes`

Returns the unescaped string value for `key` (or canonical text representation for scalars), or
`fallback` if absent.

### `toml_get_int(doc: TomlDoc, key: bytes, fallback: int) -> int`

Returns the parsed integer value for `key` when present with kind `TOML_VAL_INT`, or `fallback`.

### `toml_get_bool(doc: TomlDoc, key: bytes, fallback: bool) -> bool`

Returns the parsed boolean value for `key` when present with kind `TOML_VAL_BOOL`, or `fallback`.

### `toml_get_array_len(doc: TomlDoc, key: bytes) -> int`

Returns the number of elements in array `key`, or `0` if absent or not an array.

- Returns `result >= 0`

### `toml_get_array_item(doc: TomlDoc, key: bytes, idx: int) -> bytes`

Returns the `idx`-th element (0-based) of array `key` as unescaped bytes, or `""` if out of range.

### `toml_key_at(doc: TomlDoc, idx: int) -> bytes`

Returns the `idx`-th dotted key in insertion order, or `""` if out of range.

### `toml_parse_probe(src: bytes, key: bytes) -> bytes`

Parses `src` and returns `toml_get_str(doc, key, "<missing>")` (or `"<err>"` on syntax failure).

| src | key | returns |
| --- | --- | --- |
| "host = \"127.0.0.1\"\n" | "host" | "127.0.0.1" |
| "[server]\nport = 8080\n" | "server.port" | "8080" |
| "[app.db]\npath = 'data/app.db'\n" | "app.db.path" | "data/app.db" |
| "a = 1\n" | "missing" | "<missing>" |
| "bad line without eq" | "bad" | "<err>" |
