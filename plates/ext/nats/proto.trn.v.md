# ext/nats/proto

Pure, Z3-verified **NATS wire protocol** and **JetStream JSON** codec (`Only: alloc`): strict
subject/token injection guards, `CONNECT`/`PUB`/`HPUB`/`SUB`/`UNSUB`/`PING`/`PONG` encoders,
`INFO`/`MSG`/`HMSG`/`PING`/`PONG`/`+OK`/`-ERR` line parser, `NATS/1.0` header lookup, and
JetStream stream/consumer/PubAck JSON helpers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Constants
- `OP_UNKNOWN = 0`
- `OP_INFO = 1`
- `OP_MSG = 2`
- `OP_HMSG = 3`
- `OP_PING = 4`
- `OP_PONG = 5`
- `OP_OK = 6`
- `OP_ERR = 7`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `nats_valid_token(s: bytes) -> bool`
Returns `true` iff `s` is non-empty (`1..=512` bytes) and contains only printable non-whitespace
ASCII characters (`33..=126`), preventing CR/LF/space protocol injection.
- When `len(s) == 0`, returns `not result`

| s | returns |
| --- | --- |
| "orders.created" | true |
| "bad subject" | false |
| "bad\r\nPING" | false |
| "" | false |

### `nats_encode_connect(name: bytes, user: bytes, pass: bytes, auth_token: bytes, verbose: bool) -> bytes`
Encodes a `CONNECT {...}\r\n` JSON command line with `headers: true`, `no_responders: true`,
`protocol: 1`, JSON-escaped client name and optional `user`/`pass` or `auth_token` credentials.
- Returns `len(result) >= 20`

### `nats_encode_pub(subject: bytes, reply_to: bytes, payload: bytes) -> bytes`
Encodes `PUB <subject> [<reply_to>] <#bytes>\r\n<payload>\r\n`, returning empty bytes if
`subject` is invalid or `reply_to` is non-empty and invalid.
- When `len(subject) == 0`, returns `len(result) == 0`

| subject | reply_to | payload | returns |
| --- | --- | --- | --- |
| "events.a" | "" | "hi" | "PUB events.a 2\r\nhi\r\n" |
| "events.a" | "_INBOX.1" | "ok" | "PUB events.a _INBOX.1 2\r\nok\r\n" |
| "bad subj" | "" | "hi" | "" |

### `nats_encode_hpub(subject: bytes, reply_to: bytes, headers_kv: bytes, payload: bytes) -> bytes`
Encodes `HPUB <subject> [<reply_to>] <#hdr> <#total>\r\nNATS/1.0\r\n<headers>\r\n<payload>\r\n`
from newline-separated `Key: Value` lines in `headers_kv` (filtering CR/LF injection).
Returns empty bytes if `subject` (or non-empty `reply_to`) is invalid.
- When `len(subject) == 0`, returns `len(result) == 0`

| subject | reply_to | headers_kv | payload | returns |
| --- | --- | --- | --- | --- |
| "events.h" | "" | "X-Env: prod" | "hi" | "HPUB events.h 25 27\r\nNATS/1.0\r\nX-Env: prod\r\n\r\nhi\r\n" |
| "" | "" | "X-Env: prod" | "hi" | "" |

### `nats_encode_sub(subject: bytes, queue_group: bytes, sid: int) -> bytes`
Encodes `SUB <subject> [<queue_group>] <sid>\r\n`. Returns empty bytes if `sid < 1` or any
token is invalid.
- When `sid < 1`, returns `len(result) == 0`

| subject | queue_group | sid | returns |
| --- | --- | --- | --- |
| "orders.*" | "" | 1 | "SUB orders.* 1\r\n" |
| "orders.*" | "workers" | 2 | "SUB orders.* workers 2\r\n" |
| "orders.*" | "" | 0 | "" |

### `nats_encode_unsub(sid: int, max_msgs: int) -> bytes`
Encodes `UNSUB <sid> [<max_msgs>]\r\n` (omitting `max_msgs` when `max_msgs <= 0`).
Returns empty bytes when `sid < 1`.
- When `sid < 1`, returns `len(result) == 0`

| sid | max_msgs | returns |
| --- | --- | --- |
| 1 | 0 | "UNSUB 1\r\n" |
| 3 | 5 | "UNSUB 3 5\r\n" |
| 0 | 1 | "" |

### `nats_encode_ping() -> bytes`
Returns `"PING\r\n"`.
- Returns `len(result) == 6`

### `nats_encode_pong() -> bytes`
Returns `"PONG\r\n"`.
- Returns `len(result) == 6`

### `nats_parse_line(line: bytes) -> NatsLine`
Parses a single CR/LF-stripped NATS server protocol line (`INFO`, `MSG`, `HMSG`, `PING`, `PONG`,
`+OK`, `-ERR`) into `NatsLine(ok, kind, subject, sid, reply_to, hdr_bytes, total_bytes, arg)`.
- When `len(line) == 0`, returns `not result.ok`

### `nats_parse_header_value(raw_hdrs: bytes, key: bytes) -> bytes`
Extracts the trimmed value of header `key` (case-insensitive) from a `NATS/1.0\r\n...\r\n\r\n`
header block, or returns `""` if absent.
- When `len(key) == 0`, returns `len(result) == 0`

| raw_hdrs | key | returns |
| --- | --- | --- |
| "NATS/1.0\r\nX-Trace: abc-123\r\n\r\n" | "x-trace" | "abc-123" |
| "NATS/1.0\r\nX-Trace: abc-123\r\n\r\n" | "missing" | "" |

### `nats_info_tls_required(info_json: bytes) -> bool`
Returns `true` iff server `INFO` JSON declares `"tls_required": true`.

| info_json | returns |
| --- | --- |
| "{\"server_id\":\"N1\",\"tls_required\":true}" | true |
| "{\"server_id\":\"N1\",\"tls_required\":false}" | false |
| "{\"server_id\":\"N1\"}" | false |

### `nats_js_stream_create_subject(stream: bytes) -> bytes`
Returns `"$JS.API.STREAM.CREATE." + stream`, or `""` if `stream` is not a valid NATS token.
- When `len(stream) == 0`, returns `len(result) == 0`

| stream | returns |
| --- | --- |
| "ORDERS" | "$JS.API.STREAM.CREATE.ORDERS" |
| "" | "" |

### `nats_js_stream_create_body(stream: bytes, subject_pattern: bytes) -> bytes`
Builds the JetStream `STREAM.CREATE` JSON request body (`storage: "memory"`).
- Returns `len(result) >= 2`

### `nats_js_consumer_create_subject(stream: bytes, durable: bytes) -> bytes`
Returns `"$JS.API.CONSUMER.DURABLE.CREATE." + stream + "." + durable`, or `""` if invalid.
- When `len(stream) == 0`, returns `len(result) == 0`

| stream | durable | returns |
| --- | --- | --- |
| "ORDERS" | "worker1" | "$JS.API.CONSUMER.DURABLE.CREATE.ORDERS.worker1" |
| "" | "worker1" | "" |

### `nats_js_consumer_next_subject(stream: bytes, durable: bytes) -> bytes`
Returns `"$JS.API.CONSUMER.MSG.NEXT." + stream + "." + durable`, or `""` if invalid.
- When `len(stream) == 0`, returns `len(result) == 0`

| stream | durable | returns |
| --- | --- | --- |
| "ORDERS" | "worker1" | "$JS.API.CONSUMER.MSG.NEXT.ORDERS.worker1" |
| "" | "worker1" | "" |

### `nats_js_parse_pub_ack(json_body: bytes) -> NatsPubAck`
Parses a JetStream publish acknowledgement JSON (`{"stream":"...","seq":N}`) into
`NatsPubAck(ok, stream, seq, error_msg)`.
- When `len(json_body) == 0`, returns `not result.ok`
