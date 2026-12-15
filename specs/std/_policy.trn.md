# std

Directory-wide capability and resource ceiling for the Terrane standard library (`std`).
Each sub-plate narrows its own `_policy.trn.md` ceiling strictly further.

## Permissions
- Only: `alloc, io, clock, rng, async, fs, http, db, net`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
