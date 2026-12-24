# ext/amqp/tests

Offline unit test suite for `ext/amqp/wire` AMQP 0-9-1 binary framing, method codecs, and
content-header/delivery parsers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/amqp` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked
