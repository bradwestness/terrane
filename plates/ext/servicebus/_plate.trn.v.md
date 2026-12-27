# ext/servicebus

Pure-Terrane, zero-C-dependency, Z3-verified **Azure Service Bus** client speaking **OASIS AMQP 1.0**
over TCP (`5672`, local Azure Service Bus Emulator) and RFC 8446 TLS 1.3 (`5671`, Azure Service Bus
cloud `*.servicebus.windows.net`). Supports Azure connection strings, HMAC-SHA256 SAS tokens and
Microsoft Entra ID JWT bearer tokens over `$cbs` Claims-Based Security (`put-token`), Queues, Topics,
Subscriptions, application properties, Peek-Lock receive with `Complete` / `Abandon` / `Dead-Letter`
(`$deadletterqueue`), and `ext/cel/eval` JSON message filtering.

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)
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
