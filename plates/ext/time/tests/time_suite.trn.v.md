# ext/time/tests/time_suite

Native unit tests verifying `ext/time/{instant,civil,zone,format,system_clock}`: normalized
`Duration`/`Instant`/`Interval` math, end-of-month clamped civil arithmetic, date adjusters,
ISO-8601 week dates, business-day schedules with holidays, NodaTime-style DST spring-forward gap &
fall-back ambiguity resolution anchored on UTC + IANA `tz_id`, RFC 9557 round-trips, pattern /
RFC 2822 / RFC 9110 / relative formatting, and `system_clock` helpers.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/time` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Tests

### `test_duration_instant_interval() -> bool`

Verifies Euclidean `Duration` normalization, ISO-8601 duration parsing/formatting, `Instant` math,
and half-open `Interval` containment/intersection.

### `test_civil_math_adjusters_weeks_and_business_days() -> bool`

Verifies `LocalDate` month/year end-of-month clamping, quarter/weekday/nth-in-month adjusters,
ISO-8601 week dates, business days with holidays, `Period` math, and `DateInterval`.

### `test_zoned_dst_gaps_ambiguity_and_rfc9557() -> bool`

Verifies IANA `tz_id` enforcement (rejecting bare numeric offsets), US spring-forward DST gap
detection and lenient jump, US fall-back DST ambiguity earlier/later resolution, DST-preserving
civil day addition vs 24h physical duration addition, and RFC 9557 round-trips.

### `test_formatting() -> bool`

Verifies LDML pattern formatting (local & zoned), RFC 2822, RFC 9110, and relative time
formatting.
