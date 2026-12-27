# ext/servicebus/tests/servicebus_suite

Unit tests covering OASIS AMQP 1.0 frame headers, primitive/compound/described encoding & value
skipping, Azure Service Bus connection string parsing (Cloud TLS vs. Emulator TCP), HMAC-SHA256
SAS token signing, `$cbs` `put-token` framing, `Transfer` multi-section round-trips, and
`Disposition` (`Accepted`/`Abandon`/`Dead-Letter`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/servicebus/amqp1_codec` (allow: `alloc`)
- `ext/servicebus/auth` (allow: `alloc`)
- `ext/servicebus/wire` (allow: `alloc`)
- `ext/servicebus/wire_session` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Tests

### `test_amqp1_codec_roundtrip() -> bool`
Verifies AMQP 1.0 protocol headers, frame wrapping/parsing, primitive encoders, and `amqp1_skip_val`.

### `test_auth_conn_str_and_sas() -> bool`
Verifies Azure Service Bus connection string parsing (Cloud TLS `5671` vs. Emulator TCP `5672`),
path builders, and deterministic HMAC-SHA256 SAS token generation.

### `test_wire_transfer_cbs_and_disposition() -> bool`
Verifies `Transfer` encoding + decoding round-trip (Properties + ApplicationProperties + Data),
`$cbs` `put-token` framing, `SaslOutcome` decoding, and `Disposition` `Accepted`/`Dead-Letter` parsing.

### `test_wire_session_mode_codecs() -> bool`
Verifies AMQP 1.0 Session Mode `group-id` (`SessionId`) Transfer round-trip, `com.microsoft:session-filter`
specific-session and accept-next-available (`null`) Attach framing, and peer `Attach` `session_id` extraction.
