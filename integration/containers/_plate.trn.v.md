# integration/containers

Real-image Testcontainers integration suites driven by `ext/testcontainers` (`docker` or `podman`)
against pinned upstream OCI images for `ext/redis`, `ext/postgres`, `ext/mysql`, `ext/mssql`,
`ext/mongo`, and `ext/kafka`. Kept outside `plates/**/tests/` so `terrane test plates` stays
offline and deterministic; run on demand locally via `terrane run integration/containers/<db>.trn.v.md`
or via the dispatch-only `.github/workflows/container-integration.yml` workflow.

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, proc, rng`

## Dependencies
- `std` (allow: `alloc, async, clock, fs, http, io, net, proc, rng`)
- `ext` (allow: `alloc, async, clock, fs, http, io, net, proc, rng`)
- `ext/redis` (allow: `alloc, clock, fs, net, rng`)
- `ext/postgres` (allow: `alloc, clock, fs, net, rng`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
