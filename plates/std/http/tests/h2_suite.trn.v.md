# std/http/tests/h2_suite

Native Terrane unit tests for `std/http/h2` covering RFC 9113 framing, PADDED/PRIORITY
stripping, HEADERS+CONTINUATION splitting, SETTINGS/PING/WINDOW_UPDATE/RST_STREAM/GOAWAY,
flow-control overflow rejection, and `Upgrade: h2c` detection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_h2_rfc9113_framing_and_flow_control() -> bool`

Verifies RFC 9113 connection preface, `SETTINGS`/`ACK`, `PING`, `WINDOW_UPDATE`, `RST_STREAM`,
`GOAWAY`, `PADDED` + `PRIORITY` frame stripping, `HEADERS` + `CONTINUATION` splitting, `DATA`
chunking, `2^31 - 1` flow-control overflow detection, and `Upgrade: h2c` detection.
