# std/net/tests/udp_suite

Native Terrane unit tests for `std/net/udp` peer-address encoding/decoding and `std/net/tcp::set_ktls`
invalid-argument guards.

## Permissions
- Only: `alloc`

## Dependencies
- `std/net` (allow: `alloc`)

## Limits
- Wasm size: <= 20 KB
- Memory: <= 256 KB
- Fuel: <= 120,000
- Overflow: checked

## Tests

### `test_udp_peer_encoding() -> bool`

Verifies IPv4-mapped (`::ffff:127.0.0.1:4433`) and IPv6 (`::1:8443`) 18-byte peer encoding,
port extraction, and invalid-input rejection.
