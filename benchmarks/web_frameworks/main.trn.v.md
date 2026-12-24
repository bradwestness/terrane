# web_frameworks/main

Multi-core `SO_REUSEPORT` HTTP/1.1 server entrypoint for `the-benchmarker/web-frameworks` v2
(listening on `0.0.0.0:3000`, configurable via `--port` or `PORT`). Dispatches all 6 v2 routes
to the Z3-verified `web_frameworks/core` module with zero-copy `16 KiB` fast-path slabs and a
scoped `(arena_scope ...)` streaming large-body reader (up to `4 MiB`) for `POST /upload`.

## Permissions
- Only: `alloc, io, clock, fs, net, async`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/async` (allow: `alloc, async`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, io, clock, fs, net`)

## Limits
- Wasm size: <= 192 KB
- Max fn params: <= 12
- Max fn branches: <= 60
- Max loop depth: <= 4
- Max fn lines: <= 150
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `main(argv: bytes) -> int`
Starts the multi-core HTTP/1.1 benchmark server on `0.0.0.0:3000` (or `--port <N>` / `$PORT`,
`--workers <N>`), serving the complete 6-route `web-frameworks` v2 contract until signaled.
- Unchecked: `long-running multi-core HTTP/1.1 benchmark server entrypoint`
