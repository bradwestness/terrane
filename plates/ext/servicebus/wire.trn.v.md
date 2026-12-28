# ext/servicebus/wire

Pure (`Only: alloc`), Z3-verified OASIS AMQP 1.0 performative builders and message decoders for
Azure Service Bus (`SASL-Init`, `Open`, `Begin`, `Attach`, `Flow`, `$cbs` `put-token`, `Transfer`,
`Disposition` with `Accepted`/`Modified`/`Rejected` dead-letter error info, `Detach`, `Close`,
and multi-section message parser).

## Constants
- `OUTCOME_ACCEPTED = 0`
- `OUTCOME_ABANDON = 1`
- `OUTCOME_DEAD_LETTER = 2`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/servicebus/amqp1_codec` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `sb_sasl_init_frame(mechanism: bytes) -> bytes`
Builds an AMQP 1.0 SASL `SaslInit` (`0x41`) frame selecting `mechanism` (e.g. `"MSSBCBS"` or
`"ANONYMOUS"`) with empty initial-response.
- Returns `len(result) >= 10`

### `sb_open_frame(container_id: bytes, hostname: bytes) -> bytes`
Builds an AMQP 1.0 `Open` (`0x10`) performative frame advertising `max-frame-size = 65536`,
`channel-max = 255`, and `idle-time-out = 60000` ms.
- Returns `len(result) >= 10`

### `sb_begin_frame(next_out_id: int, in_win: int, out_win: int) -> bytes`
Builds an AMQP 1.0 `Begin` (`0x11`) performative frame on channel `0`.
- Given `next_out_id >= 0 and in_win >= 1 and out_win >= 1`
- Returns `len(result) >= 10`

### `sb_attach_sender_frame(name: bytes, handle: int, target_addr: bytes) -> bytes`
Builds an AMQP 1.0 sender `Attach` (`0x12`, `role=false`, `snd-settle-mode=unsettled`) targeting
`target_addr` (e.g. `"$cbs"`, `"queue.1"`, or `"topic.1"`).
- Given `handle >= 0`
- Returns `len(result) >= 10`

### `sb_attach_receiver_frame(name: bytes, handle: int, source_addr: bytes, peek_lock: bool) -> bytes`
Builds an AMQP 1.0 receiver `Attach` (`0x12`, `role=true`) sourcing from `source_addr`. When
`peek_lock` is `true`, uses `snd-settle-mode=0 (unsettled)` and `rcv-settle-mode=1 (second)` so
messages remain locked until settled via `Complete`/`Abandon`/`Dead-Letter`.
- Given `handle >= 0`
- Returns `len(result) >= 10`

### `sb_flow_frame(next_in_id: int, next_out_id: int, handle: int, delivery_count: int, link_credit: int) -> bytes`
Builds an AMQP 1.0 `Flow` (`0x13`) performative granting `link_credit` on receiver `handle`.
- Given `next_in_id >= 0 and next_out_id >= 0 and handle >= 0 and delivery_count >= 0 and link_credit >= 0`
- Returns `len(result) >= 10`

### `sb_cbs_put_token_frame(handle: int, delivery_id: int, reply_to: bytes, msg_id: bytes, token_type: bytes, audience_uri: bytes, token: bytes) -> bytes`
Builds a settled `$cbs` `put-token` `Transfer` (`0x14`) frame carrying `Properties`,
`ApplicationProperties` (`operation="put-token"`, `type=token_type`, `name=audience_uri`), and
`AmqpValue(token)`.
- Given `handle >= 0 and delivery_id >= 0`
- Returns `len(result) >= 10`

### `sb_transfer_message_frame(handle: int, delivery_id: int, message_id: bytes, subject: bytes, correlation_id: bytes, content_type: bytes, app_props_kv: bytes, body: bytes) -> bytes`
Builds an unsettled AMQP 1.0 `Transfer` (`0x14`) frame containing `Properties` (`0x73`), optional
`ApplicationProperties` (`0x74`, parsed from newline-separated `key=value` lines in `app_props_kv`),
and `Data` (`0x75`) carrying `body`.
- Given `handle >= 0 and delivery_id >= 0`
- Returns `len(result) >= 10`

### `sb_disposition_frame(delivery_id: int, outcome_kind: int, dlq_reason: bytes, dlq_desc: bytes) -> bytes`
Builds a receiver `Disposition` (`0x15`, `role=true`, `settled=true`) frame for `delivery_id`:
`OUTCOME_ACCEPTED (0)` -> `Accepted (0x24)`; `OUTCOME_ABANDON (1)` -> `Modified (0x27, delivery-failed=true)`;
`OUTCOME_DEAD_LETTER (2)` -> `Rejected (0x25)` with Azure Service Bus `com.microsoft:dead-letter`
error condition and `DeadLetterReason`/`DeadLetterErrorDescription` info map.
- Given `delivery_id >= 0 and 0 <= outcome_kind <= 2`
- Returns `len(result) >= 10`

### `sb_detach_frame(handle: int, closed: bool) -> bytes`
Builds an AMQP 1.0 `Detach` (`0x16`) frame for link `handle`.
- Given `handle >= 0`
- Returns `len(result) >= 10`

### `sb_close_frame() -> bytes`
Builds an AMQP 1.0 `Close` (`0x18`) frame.
- Returns `len(result) >= 10`

### `sb_parse_sasl_outcome(payload: bytes) -> int`
Parses a `SaslOutcome` (`0x44`) frame payload and returns its outcome code (`0` = OK, `1..=4` =
auth error, or `-1` on malformed payload).
- Returns `result >= -1`

| payload | returns |
| --- | --- |
| "" | -1 |
| b"\x00\x53\x44\xc0\x03\x01\x50\x00" | 0 |
| b"\x00\x53\x44\xc0\x03\x01\x50\x01" | 1 |

### `sb_parse_attach_handle(payload: bytes) -> int`
Parses an AMQP 1.0 `Attach` (`0x12`) performative payload and returns the peer's assigned link
`handle` (`>= 0`), or `-1` if not a valid `Attach` frame.
- Returns `result >= -1`

| payload | returns |
| --- | --- |
| "" | -1 |

### `sb_parse_disposition_accepted(payload: bytes) -> int`
Inspects a `Disposition` (`0x15`) frame payload and returns `1` if its delivery-state is
`Accepted` (`0x24`), `0` if it is a non-accepted disposition (e.g. `Rejected`), or `-1` if not a
valid `Disposition` frame.
- Returns `-1 <= result <= 1`

| payload | returns |
| --- | --- |
| "" | -1 |

### `sb_parse_transfer(payload: bytes) -> ParsedTransfer`
Parses an AMQP 1.0 `Transfer` (`0x14`) frame payload, extracting `handle`, `delivery_id`,
`delivery_tag`, `more`, `Properties` (`message_id`, `subject`, `correlation_id`, `content_type`),
`ApplicationProperties` (including numeric `cbs_status` for `$cbs` replies and `k=v\n` flattened
string properties), and the `Data` (`0x75`) or `AmqpValue` (`0x77`) body.
- When `len(payload) == 0`, returns `not result.ok`
