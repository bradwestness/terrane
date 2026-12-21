# ext/config/dotenv

Zero-dependency `.env` file parser (`Only: alloc`) supporting `#` comments, optional `export`
prefixes, single/double-quoted values with escape sequences, and O(1) lookup via `StrMapI64`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `dotenv_parse(src: bytes) -> EnvMap`

Parses `.env` content `src` into an indexed `EnvMap` (up to 1,024 entries).

### `dotenv_has(m: EnvMap, key: bytes) -> bool`

Returns `true` if `key` is defined in `m`.

### `dotenv_get(m: EnvMap, key: bytes, fallback: bytes) -> bytes`

Returns the value associated with `key` in `m`, or `fallback` if absent.

### `dotenv_count(m: EnvMap) -> int`

Returns the number of key-value pairs stored in `m`.

- Returns `result >= 0`

### `dotenv_probe(src: bytes, key: bytes) -> bytes`

Parses `.env` content `src` and returns `dotenv_get(m, key, "<missing>")`.

| src | key | returns |
| --- | --- | --- |
| "PORT=8080\nHOST=localhost\n" | "PORT" | "8080" |
| "export API_KEY=\"s3cr3t\"\n" | "API_KEY" | "s3cr3t" |
| "# comment\nMSG='hello # world'\n" | "MSG" | "hello # world" |
| "A=1 # trailing comment\n" | "A" | "1" |
| "A=1\n" | "MISSING" | "<missing>" |
