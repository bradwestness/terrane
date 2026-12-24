# ext/amqp/wire

Pure, Z3-verified **AMQP 0-9-1** binary framing and method codec (`Only: alloc`): 8-byte
protocol header, frame envelope encoding/decoding (`METHOD`/`HEADER`/`BODY`/`HEARTBEAT`),
SASL `PLAIN` `Connection.Start-Ok`, `Connection.Tune`/`Tune-Ok`/`Open`/`Close`, `Channel.Open`,
`Confirm.Select`, `Exchange.Declare`, `Queue.Declare`/`Bind`, and `Basic.{Qos,Publish,Consume,
Deliver,Get,Get-Ok,Ack,Nack}` encoders and decoders.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Constants
- `FRAME_METHOD = 1`
- `FRAME_HEADER = 2`
- `FRAME_BODY = 3`
- `FRAME_HEARTBEAT = 8`
- `FRAME_END = 206`
- `CLASS_CONNECTION = 10`
- `CLASS_CHANNEL = 20`
- `CLASS_EXCHANGE = 40`
- `CLASS_QUEUE = 50`
- `CLASS_BASIC = 60`
- `CLASS_CONFIRM = 85`
- `M_CONN_START = 10`
- `M_CONN_START_OK = 11`
- `M_CONN_TUNE = 30`
- `M_CONN_TUNE_OK = 31`
- `M_CONN_OPEN = 40`
- `M_CONN_OPEN_OK = 41`
- `M_CONN_CLOSE = 50`
- `M_CONN_CLOSE_OK = 51`
- `M_CHAN_OPEN = 10`
- `M_CHAN_OPEN_OK = 11`
- `M_CHAN_CLOSE = 40`
- `M_CHAN_CLOSE_OK = 41`
- `M_EX_DECLARE = 10`
- `M_EX_DECLARE_OK = 11`
- `M_Q_DECLARE = 10`
- `M_Q_DECLARE_OK = 11`
- `M_Q_BIND = 20`
- `M_Q_BIND_OK = 21`
- `M_BASIC_QOS = 10`
- `M_BASIC_QOS_OK = 11`
- `M_BASIC_CONSUME = 20`
- `M_BASIC_CONSUME_OK = 21`
- `M_BASIC_PUBLISH = 40`
- `M_BASIC_DELIVER = 60`
- `M_BASIC_GET = 70`
- `M_BASIC_GET_OK = 71`
- `M_BASIC_GET_EMPTY = 72`
- `M_BASIC_ACK = 80`
- `M_BASIC_NACK = 120`
- `M_CONFIRM_SELECT = 10`
- `M_CONFIRM_SELECT_OK = 11`

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `amqp_protocol_header() -> bytes`
Returns the 8-byte AMQP 0-9-1 protocol header `"AMQP\x00\x00\x09\x01"`.
- Returns `len(result) == 8`

### `amqp_heartbeat_frame() -> bytes`
Returns the 8-byte AMQP 0-9-1 heartbeat frame (`type=8, channel=0, size=0, end=0xCE`).
- Returns `len(result) == 8`

### `amqp_encode_frame(frame_type: int, channel: int, payload: bytes) -> bytes`
Wraps `payload` in `[type u8][channel u16_be][size u32_be][payload][0xCE]`.
- Returns `len(result) >= 8`

| frame_type | channel | payload | returns |
| --- | --- | --- | --- |
| 8 | 0 | "" | "\x08\x00\x00\x00\x00\x00\x00\xce" |

### `amqp_parse_frame_hdr(hdr7: bytes) -> AmqpFrameHdr`
Parses a 7-byte AMQP frame header into `AmqpFrameHdr(ok, frame_type, channel, size)`.
- When `len(hdr7) < 7`, returns `not result.ok`

### `amqp_parse_method_id(payload: bytes) -> AmqpMethodId`
Extracts `(class_id, method_id)` from a `FRAME_METHOD` payload.
- When `len(payload) < 4`, returns `not result.ok`

### `amqp_encode_start_ok(username: bytes, password: bytes) -> bytes`
Encodes a `Connection.Start-Ok` frame using SASL `PLAIN` (`"\x00" + username + "\x00" + password`),
`terrane` client properties, and `en_US` locale.
- Returns `len(result) >= 24`

### `amqp_parse_tune(payload: bytes) -> AmqpTune`
Parses a `Connection.Tune` payload into `AmqpTune(ok, channel_max, frame_max, heartbeat)`.
- When `len(payload) < 12`, returns `not result.ok`

### `amqp_encode_tune_ok(channel_max: int, frame_max: int, heartbeat: int) -> bytes`
Encodes a `Connection.Tune-Ok` frame on channel 0.
- Returns `len(result) == 20`

### `amqp_encode_conn_open(vhost: bytes) -> bytes`
Encodes a `Connection.Open` frame on channel 0 for `vhost`.
- Returns `len(result) >= 15`

### `amqp_encode_conn_close(reply_code: int, reply_text: bytes) -> bytes`
Encodes a `Connection.Close` frame on channel 0.
- Returns `len(result) >= 19`

### `amqp_encode_channel_open(channel: int) -> bytes`
Encodes a `Channel.Open` frame on `channel`.
- Returns `len(result) == 13`

### `amqp_encode_confirm_select(channel: int) -> bytes`
Encodes a RabbitMQ `Confirm.Select` frame (`nowait = false`) on `channel`.
- Returns `len(result) == 13`

### `amqp_encode_exchange_declare(channel: int, exchange: bytes, ex_type: bytes, durable: bool) -> bytes`
Encodes an `Exchange.Declare` frame on `channel`.
- Returns `len(result) >= 21`

### `amqp_encode_queue_declare(channel: int, queue: bytes, durable: bool) -> bytes`
Encodes a `Queue.Declare` frame on `channel`.
- Returns `len(result) >= 20`

### `amqp_parse_queue_declare_ok(payload: bytes) -> AmqpQueueOk`
Parses a `Queue.Declare-Ok` payload into `AmqpQueueOk(ok, queue, msg_count, consumer_count)`.
- When `len(payload) < 13`, returns `not result.ok`

### `amqp_encode_queue_bind(channel: int, queue: bytes, exchange: bytes, routing_key: bytes) -> bytes`
Encodes a `Queue.Bind` frame on `channel`.
- Returns `len(result) >= 22`

### `amqp_encode_basic_qos(channel: int, prefetch_count: int) -> bytes`
Encodes a `Basic.Qos` frame on `channel`.
- Returns `len(result) == 19`

### `amqp_encode_basic_publish(channel: int, exchange: bytes, routing_key: bytes, content_type: bytes, body: bytes) -> bytes`
Encodes the complete `Basic.Publish` sequence: `FRAME_METHOD` + `FRAME_HEADER` (with `body_size`
and optional `content_type` property) + chunked `FRAME_BODY` frames (`<= 131064` B each).
- Returns `len(result) >= 40`

### `amqp_encode_basic_consume(channel: int, queue: bytes, consumer_tag: bytes, no_ack: bool) -> bytes`
Encodes a `Basic.Consume` frame on `channel`.
- Returns `len(result) >= 21`

### `amqp_encode_basic_get(channel: int, queue: bytes, no_ack: bool) -> bytes`
Encodes a `Basic.Get` frame on `channel`.
- Returns `len(result) >= 16`

### `amqp_encode_basic_ack(channel: int, delivery_tag: int, multiple: bool) -> bytes`
Encodes a `Basic.Ack` frame on `channel`.
- Returns `len(result) == 21`

### `amqp_encode_basic_nack(channel: int, delivery_tag: int, multiple: bool, requeue: bool) -> bytes`
Encodes a `Basic.Nack` frame on `channel`.
- Returns `len(result) == 21`

### `amqp_parse_basic_deliver(payload: bytes) -> AmqpDeliverMeta`
Parses a `Basic.Deliver` payload into `AmqpDeliverMeta(ok, consumer_tag, delivery_tag, redelivered, exchange, routing_key)`.
- When `len(payload) < 16`, returns `not result.ok`

### `amqp_parse_basic_get_ok(payload: bytes) -> AmqpDeliverMeta`
Parses a `Basic.Get-Ok` payload into `AmqpDeliverMeta`.
- When `len(payload) < 19`, returns `not result.ok`

### `amqp_parse_content_header(payload: bytes) -> AmqpContentHdr`
Parses a `FRAME_HEADER` payload into `AmqpContentHdr(ok, class_id, body_size, content_type)`.
- When `len(payload) < 14`, returns `not result.ok`

### `amqp_parse_close_reason(payload: bytes) -> bytes`
Extracts the human-readable `reply_text` from a `Connection.Close` or `Channel.Close` payload.
- When `len(payload) < 7`, returns `len(result) == 0`

| payload | returns |
| --- | --- |
| "\x00\x0a\x00\x32\x01\x93\x06ACCESS\x00\x00\x00\x00" | "ACCESS" |
| "" | "" |
