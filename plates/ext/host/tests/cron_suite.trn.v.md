# ext/host/tests/cron_suite

Native unit tests for `ext/host/cron` verifying 5-field cron parsing, ranges/steps/lists,
presets (`@hourly`, `@daily`, `@weekly`, `@monthly`, `@yearly`), invalid syntax rejection,
`cron_matches`, and `cron_next_after` across day/month/leap-day rollovers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/time` (allow: `alloc`)
- `ext/host` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Tests

### `test_cron_parse_and_next() -> bool`

Verifies 5-field cron expressions, presets, invalid expression rejection, and exact UTC next-fire
timestamps including leap-day `2024-02-29` and year rollovers.
