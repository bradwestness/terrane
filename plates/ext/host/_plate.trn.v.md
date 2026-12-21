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

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, clock, rng, fs, http, io, net`)
- `ext/config` (allow: `alloc`)
- `ext/otel` (allow: `alloc, async, clock, fs, http, io, net, rng`)
- `ext/log` (allow: `alloc, async, clock, fs, http, io, net, rng`)

## Limits
- Wasm size: <= 200 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
