# ext/log/tests/log_suite

Native unit tests for `ext/log/record`: level parsing, structured JSONL formatting with trace &
request IDs, ANSI vs plain pretty formatting, and pure-`alloc` `LogBuf` accumulation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/text` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)
- `ext/log` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Tests

### `test_log_formatting_and_buf() -> bool`

Verifies JSONL trace/req_id correlation, ANSI/plain pretty lines, and pure-`alloc` `LogBuf`
push/count/clear semantics.
