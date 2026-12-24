# integration/containers/rabbitmq/main

Real-image Testcontainers integration suite exercising `ext/amqp/client` (AMQP 0-9-1 SASL PLAIN,
`Confirm.Select` publisher confirms, topic exchange, queue declare/bind, `Basic.Qos`,
`Basic.Publish`, `Basic.Get`, `Basic.Consume`, `amqp_consume_next_cel` JSON CEL filtering with
`Basic.Nack`, and `Basic.Ack`) against `docker.io/library/rabbitmq:4-alpine`.

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/amqp` (allow: `alloc, clock, fs, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral RabbitMQ 4 container via `ext/testcontainers`, runs live AMQP 0-9-1 +
Publisher Confirms + CEL consume assertions against it, stops and removes the container, and
returns `0` on success.
- Unchecked: `live container integration test entrypoint`
