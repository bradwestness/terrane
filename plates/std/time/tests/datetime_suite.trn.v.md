# std/time/tests/datetime_suite

Native unit tests for `std/time/datetime`: RFC 3339 parsing & formatting, leap-year validation,
calendar arithmetic, weekdays, fractional nanoseconds, and IANA winter/summer DST transitions.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/time` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Tests

### `test_rfc3339_calendar_and_iana() -> bool`

Verifies RFC 3339 parsing/formatting round-trips, invalid leap-date rejection, `add_days`/
`add_seconds`, fractional nanoseconds, and IANA DST transitions (`America/Chicago`, `Europe/London`,
`Asia/Kolkata`).
