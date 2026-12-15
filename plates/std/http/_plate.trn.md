# std/http

Capability-confined virtualized HTTP client plate (`SimHttp`) with host-allowlist confinement, virtual latency, retry backoff, and structured async endpoint racing.

## Permissions
- Only: `alloc, async, http`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 20,000
- Overflow: checked
