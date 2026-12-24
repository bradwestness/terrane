# ext/nats/tests/nats_suite

Offline tests verifying `ext/nats/proto` command encoding, protocol-injection rejection,
server line parsing (`INFO`/`MSG`/`HMSG`/`PING`/`PONG`/`+OK`/`-ERR`), `NATS/1.0` headers,
and JetStream stream/consumer/PubAck JSON helpers.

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

## Tests

### `test_nats_wire_and_headers() -> bool`
Verifies `CONNECT`, `PUB`, `HPUB`, `SUB`, `UNSUB`, injection rejection, and `MSG`/`HMSG` parsing.

### `test_nats_jetstream_helpers() -> bool`
Verifies JetStream API subject builders, stream creation JSON, and `PubAck` parsing.
