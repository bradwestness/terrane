# std

Terrane standard library meta-plate bundling:
- Pure zero-allocation primitives (`std/core`: `Only: none`)
- Growable arena containers & codecs (`std/alloc`: `Only: alloc`)
- Virtualized host & simulation plates (`std/io`, `std/time`, `std/rand`, `std/fs`, `std/http`, `std/db`, `std/sim`)

Consumers attenuate capabilities via `allow: ...` (e.g. `- std (allow: none)` exposes only `std/core`).

## Permissions
- Only: `alloc, io, clock, rng, async, fs, http, db`

## Includes
- `std/core`
- `std/alloc`
- `std/io`
- `std/time`
- `std/rand`
- `std/fs`
- `std/http`
- `std/db`
- `std/sim`
