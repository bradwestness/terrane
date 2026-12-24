# ext/amqp/tests/amqp_suite

Unit tests covering AMQP 0-9-1 frame headers, `Start-Ok` SASL PLAIN, `Tune`/`Tune-Ok`,
`Exchange.Declare`, `Queue.Declare-Ok`, multi-frame `Basic.Publish`, `Basic.Deliver` +
`Content-Header` parsing, `Basic.Ack`/`Nack`, and `Connection.Close` error extraction.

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

## Tests

### `test_amqp_frame_and_handshake_codecs() -> bool`
Verifies AMQP 0-9-1 protocol header, heartbeat frame, `Start-Ok` SASL PLAIN, `Tune` parsing,
`Tune-Ok`, `Confirm.Select`, `Queue.Declare-Ok`, and `Connection.Close` reason decoding.

### `test_amqp_publish_deliver_and_ack_codecs() -> bool`
Verifies `Basic.Publish` method+header+body framing, `Basic.Deliver`, `Basic.Get-Ok`,
`Content-Header` `content_type` parsing, and `Basic.Ack`/`Basic.Nack` bit flags.
