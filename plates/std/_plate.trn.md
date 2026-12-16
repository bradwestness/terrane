# std

Terrane standard library meta-plate bundling:
- Pure zero-allocation primitives (`std/core`: `Only: pure`)
- Growable arena containers & codecs (`std/alloc`: `Only: alloc`)
- Virtualized host, stream & simulation plates (`std/io`, `std/time`, `std/rand`, `std/async`, `std/fs`, `std/http`, `std/db`, `std/net`, `std/sim`)

Consumers attenuate capabilities via `allow: ...` (e.g. `- std (allow: pure)` exposes only `std/core`).

## Permissions
- Only: `alloc, io, clock, rng, async, fs, http, db, net`

## Includes
- `std/core`
- `std/alloc`
- `std/io`
- `std/time`
- `std/rand`
- `std/async`
- `std/fs`
- `std/http`
- `std/db`
- `std/net`
- `std/sim`

## Limits
- Wasm size: <= 20 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
