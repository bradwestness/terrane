# std

Directory-wide capability and resource ceiling for the Terrane standard library (`std`).
Each sub-plate narrows its own `_policy.trnspec.md` ceiling strictly further.

## Permissions
- Only: `alloc, io, clock, rng`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 512 KB
- Fuel: <= 50,000
