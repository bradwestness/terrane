# ext/weir/conn_http

Thin, opt-in outbound HTTP/HTTPS JSON webhook sink adapter (`ext/weir/conn_http`) wiring
`ext/http/client` (TLS 1.3 + HTTP/1.1 + HTTP/2) into `ext/weir/host` as a pluggable resilient
`SinkWriteFn` webhook dispatcher.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/weir/envelope` (allow: `alloc`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Pass `webhook_sink_write(url, timeout_ms)` inside your `WeirHost` sink dispatcher to POST transformed JSON events to downstream HTTP/HTTPS webhooks under per-sink circuit-breaker and DLQ shedding protection.

## Behavior

### `webhook_sink_write(url: bytes, timeout_ms: int) -> ext/weir/envelope::SinkWriteFn`
Constructs a pluggable outbound HTTP/HTTPS JSON webhook `SinkWriteFn` built on `ext/http/client`
that POSTs `RouteResult.out_payload` (forwarding `X-Weir-Key` when present) and returns `0` on
`2xx` or `-1` on transport/non-2xx failure so `WeirHost`'s per-sink circuit breaker and DLQ
shedding handle downstream outages automatically.
- Unchecked: `constructs ext/http/client outbound webhook SinkWriteFn closure; covered by E2E multi-source tests`
