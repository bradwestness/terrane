# ext

First-party, Z3-verified Terrane extensions library built strictly on `std/`.
Provides opt-in heavyweight codecs (such as RFC 7932 Brotli with its 122 KB static dictionary)
and ergonomic 90%-case application libraries (resilience, pluggable HTTP middleware/clients/
servers, CLI app runners, and high-level storage) without expanding `std`'s tight `<= 32 KB`
Wasm ceiling.

## Permissions
- Only: `alloc, io, clock, rng, async, fs, http, db, net, dom, proc`

## Includes
- `ext/brotli`
- `ext/resilience`
- `ext/pave`
- `ext/http`
- `ext/cli`
- `ext/storage`
- `ext/sqlite`
- `ext/bench`
- `ext/otel`
- `ext/config`
- `ext/log`
- `ext/host`
- `ext/auth`
- `ext/tls`
- `ext/grpc`
- `ext/browser`
- `ext/sql`
- `ext/cel`
- `ext/xml`
- `ext/kafka`
- `ext/mssql`
- `ext/mysql`
- `ext/mongo`
- `ext/testcontainers`
- `ext/clickhouse`
- `ext/cassandra`
- `ext/nats`
- `ext/amqp`
- `ext/servicebus`
- `ext/s3`
- `ext/dynamodb`
- `ext/search`
- `ext/qdrant`
- `ext/influxdb`
- `ext/libsql`
- `ext/rules`
- `ext/cache`
- `ext/weir`
- `ext/jobs`
- `ext/decision`
- `ext/query`
- `ext/graphql`
- `ext/odata`
- `ext/slipform`
- `ext/quic`
- `ext/time`

## Limits
- Wasm size: <= 352 KB
- Memory: <= 16 MB
- Fuel: <= 250,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
