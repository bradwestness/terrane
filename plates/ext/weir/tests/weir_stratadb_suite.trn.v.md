# ext/weir/tests/weir_stratadb_suite

Offline unit test suite verifying `SRC_STRATADB` / `SINK_STRATADB` envelope labeling and
`ext/weir/conn_stratadb` configuration builders and RFC 8259 JSON request codecs
(`EnsureConsumer`, `Subscribe`, `Checkpoint`, and `Put` for both tuple-array and prefixed string
keys).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `ext/weir/envelope` (allow: `alloc`)
- `ext/weir/conn_stratadb` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_stratadb_config_and_codecs() -> bool`
Verifies `SRC_STRATADB`/`SINK_STRATADB`, `stratadb_config_*` clamping, `EnsureConsumer`,
`Subscribe` (`from_checkpoint` vs `from_beginning` vs `from_latest`), `Checkpoint`, and `Put`
JSON payload builders (tuple array keys, prefixed string keys, valid JSON vs raw fallback).
