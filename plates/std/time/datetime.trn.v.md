# std/time/datetime

Pure, Z3-verified RFC 3339 / ISO-8601 date-time parser and formatter, proleptic Gregorian calendar
arithmetic (Howard Hinnant algorithm across years `1..=9999`), weekday/day-of-year helpers, and
UTC/fixed-offset + major IANA timezone (with US/EU/AU/NZ DST rules) offset resolution (`Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Constants
- `INVALID_OFFSET = -999999`

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` RFC 3339 / ISO-8601 and RFC 9110 HTTP-date formatting & parsing; never hand-roll calendar/leap-year math.

## Behavior

### `is_leap_year(year: int) -> bool`

Returns `true` iff `year` is a Gregorian leap year.

| year | returns |
| --- | --- |
| 2000 | true |
| 1900 | false |
| 2024 | true |
| 2025 | false |

### `days_in_month(year: int, month: int) -> int`

Returns the number of days in `month` (`1..=12`) of `year`, or `0` if `month` is out of range.

- Returns `0 <= result and result <= 31`

| year | month | returns |
| --- | --- | --- |
| 2024 | 2 | 29 |
| 2025 | 2 | 28 |
| 2025 | 4 | 30 |
| 2025 | 12 | 31 |

### `days_from_civil(year: int, month: int, day: int) -> int`

Returns the signed number of days since `1970-01-01` for Gregorian date `(year, month, day)`.

- Returns `-1000000 <= result and result <= 4000000`

| year | month | day | returns |
| --- | --- | --- | --- |
| 1970 | 1 | 1 | 0 |
| 1970 | 1 | 2 | 1 |
| 1969 | 12 | 31 | -1 |
| 2024 | 2 | 29 | 19782 |

### `day_of_week(unix_secs: int) -> int`

Returns the UTC day of week (`0` = Sunday .. `6` = Saturday) for `unix_secs`.

- Returns `0 <= result and result <= 6`

| unix_secs | returns |
| --- | --- |
| 0 | 4 |
| 86400 | 5 |
| 259200 | 0 |

### `day_of_year(year: int, month: int, day: int) -> int`

Returns the 1-based ordinal day of the year (`1..=366`), or `0` for invalid inputs.

### `from_unix_secs(unix_secs: int, offset_secs: int) -> DateTime`

Converts UTC epoch seconds `unix_secs` into a civil `DateTime` shifted by `offset_secs` (`-86340..=86340`).

### `from_unix_ns(unix_ns: int, offset_secs: int) -> DateTime`

Converts UTC epoch nanoseconds `unix_ns` into a civil `DateTime` with nanosecond precision.

### `add_seconds(dt: DateTime, delta_secs: int) -> DateTime`

Returns a new `DateTime` shifted by `delta_secs` while preserving `dt.offset_secs` and `dt.nanos`.

### `add_days(dt: DateTime, delta_days: int) -> DateTime`

Returns a new `DateTime` shifted by `delta_days` calendar days (`delta_days * 86400` seconds).

### `with_offset(dt: DateTime, offset_secs: int) -> DateTime`

Re-projects the same UTC instant `dt` into a new fixed UTC offset `offset_secs`.

### `parse_rfc3339(s: bytes) -> DateTime`

Strictly parses an RFC 3339 / ISO-8601 timestamp (`YYYY-MM-DD[T|t| ]HH:MM:SS[.f{1..9}](Z|z|[+-]HH:MM)`),
validating leap-year calendar bounds and returning `ok = false` on malformed input.

### `format_rfc3339(dt: DateTime) -> bytes`

Formats `dt` as canonical RFC 3339 (`YYYY-MM-DDTHH:MM:SS[.fff...](Z|+HH:MM|-HH:MM)`).

### `format_date(dt: DateTime) -> bytes`

Formats the local calendar date of `dt` as `YYYY-MM-DD`.

### `iana_offset_secs(tz_name: bytes, unix_secs: int) -> int`

Resolves the UTC offset in seconds for `tz_name` at UTC instant `unix_secs`, supporting `UTC`/`GMT`,
major Americas/Europe/Asia/Pacific IANA zones (including US, EU, and AU/NZ DST rules), `Etc/GMT±N`,
and fixed `±HH:MM` strings. Returns `INVALID_OFFSET` (`-999999`) for unknown timezone names.

### `in_timezone(dt: DateTime, tz_name: bytes) -> DateTime`

Converts `dt` to local civil date-time in IANA timezone `tz_name` (returning `ok = false` if unknown).
