# ext/amqp

Pure-Terrane, zero-C-dependency, Z3-verified **AMQP 0-9-1** broker client for RabbitMQ over
dual-stack TCP (`5672`) and RFC 8446 TLS 1.3 (`5671`), supporting SASL `PLAIN`, Publisher
Confirms (`Confirm.Select`), exchanges/queues/bindings, `Basic.Publish`/`Basic.Get`/
`Basic.Consume`/`Basic.Ack`/`Basic.Nack`, heartbeats, and `ext/cel/eval` JSON message filtering.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
