# integration/containers/nats/main

Real-image Testcontainers integration suite exercising `ext/nats/client` (`nats_ping`, `PUB`,
`HPUB` headers + `nats_parse_header_value`, `SUB`, `nats_next_msg_cel` JSON CEL filtering,
and JetStream stream creation, `nats_js_publish` `PubAck`, durable pull consumer, `nats_js_pull_next`,
and `nats_js_ack`) against `docker.io/library/nats:2-alpine` (`-js`).

## Dependencies
- `std` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/testcontainers` (allow: `alloc, clock, fs, io, net, proc, rng`)
- `ext/nats` (allow: `alloc, clock, fs, net, rng`)

## Behavior

### `main(args: string) -> int`
Starts an ephemeral NATS 2 + JetStream container via `ext/testcontainers`, runs live Core,
Headers, CEL filter, and JetStream assertions against it, stops and removes the container, and
returns `0` on success.
- Unchecked: `live container integration test entrypoint`
