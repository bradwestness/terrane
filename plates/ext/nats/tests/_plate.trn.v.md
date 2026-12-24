# ext/nats/tests

Offline unit test suite for `ext/nats` protocol framing, injection guards, header lookup, and
JetStream JSON codecs.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/nats` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked
