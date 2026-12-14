# std

Terrane standard library meta-plate bundling:
- Tier 0 pure primitives (`std/core`: `Only: none`)
- Tier 1 growable arena containers (`std/alloc`: `Only: alloc`)
- Tier 2 virtualized host & DST plates (`std/io`, `std/time`, `std/rand`, `std/sim`)

Consumers attenuate capabilities via `allow: ...` (e.g. `- std (allow: none)` exposes only `std/core`).

## Permissions
- Only: `alloc, io, clock, rng`

## Includes
- `std/core`
- `std/alloc`
- `std/io`
- `std/time`
- `std/rand`
- `std/sim`
