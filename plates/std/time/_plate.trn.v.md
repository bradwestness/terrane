# std/time

Virtualized wall-clock, hardware monotonic clock (`clock`), and pure RFC 3339 / ISO-8601 civil
calendar & IANA timezone date-time utilities (`datetime`).

## Permissions
- Only: `alloc, clock`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
