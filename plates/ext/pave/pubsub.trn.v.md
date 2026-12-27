# ext/pave/pubsub

Bounded in-process topic PubSub hub (`PubSubHub`) for live Server-Sent Events (`PUBSUB_SSE = 0`)
and RFC 6455 WebSocket text broadcasting (`PUBSUB_WS = 1`), with automatic dead-socket reaping and
1-line `ext/http/app` WebSocket upgrade (`res_upgrade_ws_app`).

## Constants
- `PUBSUB_SSE = 0`
- `PUBSUB_WS = 1`
- `PUBSUB_MAX_SUBS = 256`

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Guidance
- Allocate `PubSubHub` once outside `(arena_scope ...)`. Upgrade SSE with `ext/http/app::res_upgrade_sse` or WebSockets with `res_upgrade_ws_app`, then fan out via `pubsub_subscribe` / `publish_sse` / `publish_ws_text` / `heartbeat_sse`.

## Behavior

### `pubsub_new() -> PubSubHub`

Creates an empty bounded in-process topic PubSub hub supporting up to `PUBSUB_MAX_SUBS` (`256`)
live SSE and WebSocket subscribers across arbitrary topics (`<= 64` bytes per topic name).

- Unchecked: `allocates bounded PubSubHub slot tables`

### `pubsub_subscribe(hub: PubSubHub, topic: bytes, cfd: int, kind: int) -> int`

Registers open socket `cfd` on `topic` with transport `kind` (`PUBSUB_SSE` or `PUBSUB_WS`),
returning the assigned slot index (`0..=255`) or `-1` if `hub` is full or `cfd < 0` or `topic` is
empty.

- Returns `result >= -1 and result < 256`
- Unchecked: `mutates PubSubHub slot table; returns assigned slot index or -1 when full/invalid`

### `pubsub_unsubscribe(hub: PubSubHub, slot: int, close_fd: bool) -> unit`

Removes subscriber `slot` from `hub`, optionally closing its underlying TCP socket when `close_fd`
is `true`.

- Unchecked: `clears PubSubHub slot and optionally closes TCP socket`

### `pubsub_topic_count(hub: PubSubHub, topic: bytes) -> int`

Returns the number of active subscribers currently registered on `topic`.

- Returns `result >= 0 and result <= 256`
- Unchecked: `counts active slots in PubSubHub matching topic`

### `pubsub_total_count(hub: PubSubHub) -> int`

Returns the total number of active subscribers across all topics in `hub`.

- Returns `result >= 0 and result <= 256`
- Unchecked: `counts all active slots in PubSubHub`

### `pubsub_publish_sse(hub: PubSubHub, topic: bytes, event_name: bytes, data: bytes, id: bytes) -> int`

Formats a single WHATWG SSE frame via `ext/http/stream::sse_format_event` and fans it out to all
`PUBSUB_SSE` subscribers on `topic`, automatically evicting and closing dead sockets. Returns the
number of subscribers delivered to (`0..=256`).

- Returns `result >= 0 and result <= 256`
- Unchecked: `writes SSE frame to matching TCP sockets and reaps dead sockets`

### `pubsub_publish_ws_text(hub: PubSubHub, topic: bytes, msg: bytes, skip_slot: int) -> int`

Encodes a single unmasked server RFC 6455 text frame (`WS_OP_TEXT`) and fans it out to all
`PUBSUB_WS` subscribers on `topic` (skipping `skip_slot` when `>= 0` for echo suppression),
automatically evicting and closing dead sockets. Returns delivered count (`0..=256`).

- Returns `result >= 0 and result <= 256`
- Unchecked: `writes RFC 6455 text frame to matching TCP sockets and reaps dead sockets`

### `pubsub_heartbeat_sse(hub: PubSubHub, comment: bytes) -> int`

Sends an SSE keep-alive comment frame (`:<comment>\n\n`) to every `PUBSUB_SSE` subscriber in `hub`,
reaping any disconnected sockets and returning the number of surviving subscribers pinged.

- Returns `result >= 0 and result <= 256`
- Unchecked: `writes SSE heartbeat comment to all SSE TCP sockets and reaps dead sockets`

### `pubsub_apply_backplane(hub: PubSubHub, local_origin_id: bytes, raw: bytes) -> int`

Decodes a transport-agnostic `ext/pave/pubsub_backplane` JSON envelope (`raw`), suppresses
self-origin echoes matching `local_origin_id`, and fans out peer SSE or WebSocket broadcasts to
matching local subscribers in `hub`. Returns delivered subscriber count (`0..=256`).

- Returns `result >= 0 and result <= 256`
- Unchecked: `applies peer backplane broadcast to local PubSubHub subscribers`

### `res_upgrade_ws_app(res: ext/http/app::Response, req: ext/http/app::Request, protocol: bytes) -> ext/http/ws::WsConn`

Completes a server-side RFC 6455 WebSocket Upgrade directly inside an `ext/http/app::AppHandler`:
validates `GET`, `Upgrade: websocket`, `Sec-WebSocket-Version: 13`, and `Sec-WebSocket-Key`,
hijacks the live socket via `ext/http/app::res_hijack`, and returns the active `WsConn` (or a
closed `WsConn` with `400 Bad Request` written if invalid).

- Unchecked: `hijacks live ext/http/app socket and completes RFC 6455 101 Switching Protocols`
