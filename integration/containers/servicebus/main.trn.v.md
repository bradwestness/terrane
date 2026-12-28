# integration/containers/servicebus/main

Real-image Testcontainers integration suite exercising `ext/servicebus` and `ext/weir/conn_servicebus`
against Microsoft's official `mcr.microsoft.com/azure-messaging/servicebus-emulator:latest` +
`mcr.microsoft.com/mssql/server:2022-latest` with a mounted `Config.json` covering:
- **Standard Queues (`queue.1`):** Connection string parsing, AMQP 1.0 SASL `MSSBCBS`, `$cbs` SAS
  auth, Peek-Lock `Abandon` (redelivery) + `Complete`, `Dead-Letter` to `$deadletterqueue`, and
  `sb_receive_cel` JSON CEL filtering.
- **Topics & Filtered/Unfiltered Subscriptions (`topic.1`):** `ApplicationProperties` correlation
  filtering (`subscription.2` matching `prop3=value3`) and unfiltered fan-out (`subscription.3`).
- **Session Mode Queues (`session-queue`, `RequiresSession: true`):** `Properties.group-id`
  (`SessionId`) sends, pinned specific-session receive (`"sess-B"`), accept-next-available session
  receive (`""` -> `"sess-A"` in strict FIFO order), and `sb_release_session`.
- **Session Mode Topic Subscriptions (`topic.1/Subscriptions/session-sub`, `RequiresSession: true`)
  + Live Weir (`WeirHost` + `conn_servicebus`):** Both standard (`servicebus_source_poll` /
  `servicebus_sink_write`) and Session Mode (`servicebus_session_source_poll` accepting next
  available session -> `servicebus_session_sink_write` preserving FIFO `SessionId`).

## Dependencies
- `std` (allow: `alloc, async, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/servicebus` (allow: `alloc, clock, fs, net, rng`)
- `ext/weir` (allow: `alloc, async, clock, fs, io, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral multi-container Azure Service Bus Emulator + SQL Server 2022 stack mounting
`integration/containers/servicebus/Config.json`, verifies Queues, Topics, Subscriptions, Session
Mode, DLQ, CEL, and live Weir standard + session connectors, tears down both containers and the
bridge network, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
