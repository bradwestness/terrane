# ext/time

NodaTime-inspired, pure, Z3-verified date and time library built on `std/time/{clock,datetime}`.
Separates distinct calendar and timeline domains (`Instant`, `Duration`, `Interval`, `LocalDate`,
`LocalTime`, `LocalDateTime`, `Period`, `DateInterval`, `ZonedDateTime`, `LocalMapping`) so
wall-clock dates, elapsed durations, and timezone-aware instants cannot be accidentally mixed.

## Permissions
- Only: `alloc, clock`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc, clock`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
