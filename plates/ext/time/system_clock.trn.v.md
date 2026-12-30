# ext/time/system_clock

Capability-scoped NodaTime `SystemClock` helpers (`Only: alloc, clock`) bridging `std/time/clock`
into `ext/time` (`Instant`, `ZonedDateTime`, `LocalDate`). Pure `Only: alloc` modules can use
`ext/time/{instant,civil,zone,format}` without importing this module or requiring `clock`.

## Permissions
- Only: `alloc, clock`

## Dependencies
- `std/time` (allow: `alloc, clock`)
- `ext/time/instant` (allow: `alloc`)
- `ext/time/civil` (allow: `alloc`)
- `ext/time/zone` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `clock_now_instant() -> ext/time/instant::Instant`

Reads the current wall-clock timestamp from `std/time/clock::now_ns()` as a UTC `Instant`.

- Returns `result.ok and result.nanos >= 0 and result.nanos < 1000000000`

### `clock_now_in_zone(tz_id: bytes) -> ext/time/zone::ZonedDateTime`

Reads the current wall-clock `Instant` and projects it into IANA timezone `tz_id`.

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `clock_today_in_zone(tz_id: bytes) -> ext/time/civil::LocalDate`

Returns today's civil `LocalDate` in IANA timezone `tz_id`.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999)`
