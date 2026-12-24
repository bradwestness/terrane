# ext/testcontainers

Pure-Terrane, Z3-verified Testcontainers-style ephemeral container orchestration plate
(`ext/testcontainers/spec`, `ext/testcontainers/presets`, `ext/testcontainers/runtime`).
Auto-detects `docker` or `podman` (or `TERRANE_CONTAINER_CLI`), constructs safe NUL-delimited
`argv` vectors with zero shell interpolation via `std/proc/cmd`, binds ephemeral loopback ports,
waits on TCP/log/exec readiness probes with monotonic deadlines, and guarantees automatic
container cleanup via closure-scoped `tc_with_container`.

## Permissions
- Only: `alloc, clock, fs, io, net, proc, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/net` (allow: `alloc, fs, net`)
- `std/proc` (allow: `alloc, proc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 15,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
