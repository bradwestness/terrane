# std/text

Ergonomic UTF-8/ASCII text manipulation (`str`), Z3-bounded linear-time Thompson NFA regular
expressions (`regex`, ReDoS-impossible by construction), and structured URL/query/form codecs
(`url`) with zero ambient OS capabilities.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked
