# ext/log

Capability-tiered, Z3-verified pluggable structured logging library built on `std/io/term` and
`ext/otel`:
- `ext/log/record` (`Only: alloc`) — canonical severity levels (`LVL_DEBUG..LVL_ERROR`), structured
  JSON & ANSI-colored pretty formatters, and pure-`alloc` `LogBuf` scoped buffers so domain logic
  can emit trace-correlated logs with zero `io`/`net` permissions
- `ext/log/sampler` (`Only: alloc`) — bounded per-key duplicate-error suppression (`LogSampler`)
  and scoped child-logger fields (`ScopedFields` with bound key-values, W3C `TraceCtx`, and `req_id`)
- `ext/log/logger` (`Only: alloc, async, clock, fs, http, io, net, rng`) — level-filtered `Logger`
  with pluggable sink bitmasks (`SINK_PRETTY_STDOUT`, `SINK_JSON_STDOUT`, `SINK_JSON_STDERR`,
  `SINK_MEMORY`, `SINK_OTLP`, `SINK_AUTO`), `LOG_LEVEL`/`LOG_FORMAT` env auto-configuration,
  scoped child emission (`logger_emit_scoped`, `logger_info_scoped`, `logger_error_sampled`),
  `LogBuf` flushing, and OTLP/HTTP batch export

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/io` (allow: `alloc, io`)
- `ext/otel` (allow: `alloc, async, clock, fs, http, io, net, rng`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
