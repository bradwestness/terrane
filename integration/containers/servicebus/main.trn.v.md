# integration/containers/servicebus/main

Real-image Testcontainers integration suite exercising `ext/servicebus` (OASIS AMQP 1.0, SASL
`MSSBCBS`, `$cbs` `put-token` SAS auth, connection string parsing, Queue Peek-Lock `Complete` +
`Abandon` redelivery + `Dead-Letter` to `$deadletterqueue`, Topic + `ApplicationProperties`
correlation-filtered Subscriptions, and `sb_receive_cel` JSON CEL filtering) AND live
`ext/weir/host` + `ext/weir/conn_servicebus` multi-threaded routing against Microsoft's official
`mcr.microsoft.com/azure-messaging/servicebus-emulator:latest` + `mcr.microsoft.com/mssql/server:2022-latest`.

## Dependencies
- `std` (allow: `alloc, async, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/servicebus` (allow: `alloc, clock, fs, net, rng`)
- `ext/weir` (allow: `alloc, async, clock, fs, io, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral multi-container Azure Service Bus Emulator + SQL Server 2022 stack via
`ext/testcontainers/runtime::tc_with_servicebus`, runs live AMQP 1.0 + Peek-Lock + DLQ +
Topic/Subscription + CEL + Weir `conn_servicebus` assertions, tears down both containers and the
bridge network, and returns `0` on success.
- Unchecked: `live container integration test entrypoint`
