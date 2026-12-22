# std/math

Standard numeric library providing pure IEEE-754 `f64` math & transcendentals (`std/math/float`,
`Only: pure`) and Z3-verified exact base-10 fixed-point `Decimal` arithmetic with banker's rounding
plus `f64` string parsing & formatting (`std/math/decimal`, `Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
