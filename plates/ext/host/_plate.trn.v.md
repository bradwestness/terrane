# ext/host

Capability-tiered, Z3-verified application host framework unifying lifecycle management, graceful
drain, Kubernetes/systemd health probes, and per-request scoped DI (`RequestScope`):
- `ext/host/lifecycle` (`Only: alloc`) — Z3-verified monotonic lifecycle state machine
  (`INIT -> STARTING -> STARTED -> STOPPING -> STOPPED`), graceful drain deadline tracking, and
  built-in `/healthz` & `/readyz` JSON HTTP probe responses
- `ext/host/scope` (`Only: alloc, async, clock, fs, http, io, net, rng`) — singleton `HostRuntime`
  combining `HostState`, `ext/log/logger::Logger`, `ext/http/middleware::ServerMiddleware`,
  `ext/otel` traces/metrics, OS signal polling, and per-request `RequestScope` (`scope_begin` /
  `scope_authenticate_bearer` / `scope_log_*` / `scope_end`)

- `ext/host/cron` (`Only: alloc`) — standard 5-field cron expression parser, preset aliases
  (`@hourly`, `@daily`, `@weekly`, `@monthly`, `@yearly`), O(1) bitmask matching, and exact
  `cron_next_after` UTC schedule computation
- `ext/host/worker` (`Only: alloc, async, clock, fs, http, io, net, rng`) — lock-free
  `CancelToken`, CAS-backed `ConcurrencyLimit`, supervised background workers with restart backoff,
  periodic interval & cron job runners, and graceful `SIGTERM`/`SIGINT` drain

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/async` (allow: `alloc, async`)
- `std/time` (allow: `alloc, clock`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, io, net`)
- `ext/config` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/log` (allow: `alloc, async, clock, fs, http, io, net, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
