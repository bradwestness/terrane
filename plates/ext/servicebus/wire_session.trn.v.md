# ext/servicebus/wire_session

Pure (`Only: alloc`), Z3-verified OASIS AMQP 1.0 **Session Mode** wire codecs for Azure Service
Bus (`RequiresSession: true` Queues and Topic Subscriptions): `Properties.group-id` (`SessionId`)
transfer encoding, `Source.filter` (`com.microsoft:session-filter`) receiver attach frames for
both specific-session locking and accept-next-available-session (`null`), and broker-assigned
`session_id` extraction from peer `Attach` replies.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/servicebus/amqp1_codec` (allow: `alloc`)
- `ext/servicebus/wire` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `sb_attach_session_receiver_frame(name: bytes, handle: int, source_addr: bytes, session_id: bytes, peek_lock: bool) -> bytes`
Builds an AMQP 1.0 receiver `Attach` (`0x12`) frame for a session-enabled Queue or Topic
Subscription (`source_addr`) with `Source.filter = {"com.microsoft:session-filter": session_id}`
when `len(session_id) > 0`, or `{"com.microsoft:session-filter": null}` when `len(session_id) == 0`
(instructing Azure Service Bus to lock and assign the next available session).
- Given `handle >= 0`
- Returns `len(result) >= 10`

### `sb_parse_attach_session_id(payload: bytes) -> bytes`
Extracts the broker-assigned `com.microsoft:session-filter` string value from a peer `Attach`
(`0x12`) performative's `Source` (`0x28`) filter map, or returns `""` if absent or `null`.
- Returns `len(result) >= 0`

| payload | returns |
| --- | --- |
| "" | "" |
| b"\x00\x53\x12\xc0\x3e\x06\xa1\x01\x61\x43\x41\x50\x00\x50\x00\x00\x53\x28\xc0\x2f\x08\xa1\x01\x71\x40\x40\x40\x40\x40\x40\xc1\x23\x02\xa3\x1c\x63\x6f\x6d\x2e\x6d\x69\x63\x72\x6f\x73\x6f\x66\x74\x3a\x73\x65\x73\x73\x69\x6f\x6e\x2d\x66\x69\x6c\x74\x65\x72\xa1\x02\x73\x31" | "s1" |

### `sb_transfer_session_message_frame(handle: int, delivery_id: int, session_id: bytes, message_id: bytes, subject: bytes, correlation_id: bytes, content_type: bytes, app_props_kv: bytes, body: bytes) -> bytes`
Builds an unsettled AMQP 1.0 `Transfer` (`0x14`) frame carrying `Properties` (`0x73`) with
`group-id` (index `10`) set to `session_id`, optional `ApplicationProperties` (`0x74`, parsed
from newline-separated `k=v` lines), and `Data` (`0x75`) carrying `body`.
- Given `handle >= 0 and delivery_id >= 0`
- Returns `len(result) >= 10`
