# ext/time/civil

Pure, Z3-verified (`Only: alloc`) NodaTime-style civil calendar types and arithmetic: `LocalDate`,
`LocalTime`, `LocalDateTime`, `Period`, `IsoWeekDate`, and `DateInterval`. Supports end-of-month
clamped month/year arithmetic, date adjusters (start/end of month/quarter/year, next/previous/nth
weekday in month), ISO-8601 week dates, business-day math with optional holiday calendars, exact
calendar `Period` differences (`period_between_dates`), and ISO-8601 period parsing/formatting.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc`)
- `ext/time/instant` (allow: `alloc`)

## Constants
- `DOW_SUN = 0`
- `DOW_MON = 1`
- `DOW_TUE = 2`
- `DOW_WED = 3`
- `DOW_THU = 4`
- `DOW_FRI = 5`
- `DOW_SAT = 6`
- `ISO_MON = 1`
- `ISO_SUN = 7`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `LocalDate` for birthdays, billing dates, and holidays without timezone bugs.
- Use `local_date_plus_months` / `local_date_plus_years` for end-of-month clamped calendar math and `local_date_add_business_days` for weekday/holiday schedules.

## Behavior

### `local_date_new(year: int, month: int, day: int) -> LocalDate`

Constructs a validated proleptic Gregorian `LocalDate` (`1 <= year <= 9999`, `1 <= month <= 12`,
`1 <= day <= days_in_month(year, month)`).

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12 and result.day >= 1 and result.day <= 31 and result.year == year and result.month == month and result.day == day)`

### `local_date_from_epoch_days(days: int) -> LocalDate`

Converts signed days since `1970-01-01` into a `LocalDate` (invalid outside years `1..=9999`).

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12 and result.day >= 1 and result.day <= 31)`

### `local_date_to_epoch_days(d: LocalDate) -> int`

Returns signed days since `1970-01-01` for valid `LocalDate` `d` (or `0` if invalid).

- Returns `(not d.ok implies result == 0) and result >= -1000000 and result <= 4000000 and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 1) implies result == 0) and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 2) implies result == 1) and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 3) implies result == 2)`

### `local_date_parse(s: bytes) -> LocalDate`

Strictly parses an ISO-8601 civil date `YYYY-MM-DD`, validating leap-year day bounds.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12 and result.day >= 1 and result.day <= 31)`

### `local_date_format(d: LocalDate) -> bytes`

Formats a valid `LocalDate` as `YYYY-MM-DD` (or `""` if invalid).

- Returns `(not d.ok implies len(result) == 0) and ((d.ok and d.year >= 1 and d.year <= 9999 and d.month >= 1 and d.month <= 12 and d.day >= 1 and d.day <= 31) implies len(result) == 10) and (len(result) == 0 or len(result) == 10)`

### `local_date_cmp(a: LocalDate, b: LocalDate) -> int`

Compares two `LocalDate` values, returning `-1`, `0`, or `1`.

- Returns `result >= -1 and result <= 1 and (a.year < b.year implies result == -1) and (a.year > b.year implies result == 1) and ((a.year == b.year and a.month == b.month and a.day < b.day) implies result == -1)`

### `local_date_day_of_week(d: LocalDate) -> int`

Returns `0` (Sunday) .. `6` (Saturday), or `-1` if `d` is invalid.

- Returns `(not d.ok implies result == -1) and (d.ok implies (result >= 0 and result <= 6)) and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 1) implies result == 4) and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 3) implies result == 6)`

### `local_date_iso_dow(d: LocalDate) -> int`

Returns ISO-8601 day of week `1` (Monday) .. `7` (Sunday), or `0` if `d` is invalid.

- Returns `(not d.ok implies result == 0) and (d.ok implies (result >= 1 and result <= 7))`

### `local_date_day_of_year(d: LocalDate) -> int`

Returns ordinal day of year `1..=366`, or `0` if `d` is invalid.

- Returns `(not d.ok implies result == 0) and ((d.ok and d.year >= 1 and d.year <= 9999 and d.month >= 1 and d.month <= 12 and d.day >= 1 and d.day <= 31) implies result >= 1) and result >= 0 and result <= 366`

### `local_date_plus_days(d: LocalDate, delta_days: int) -> LocalDate`

Shifts `d` by `delta_days` calendar days (positive or negative).

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12 and result.day >= 1 and result.day <= 31)`

### `local_date_plus_weeks(d: LocalDate, delta_weeks: int) -> LocalDate`

Shifts `d` by `delta_weeks * 7` calendar days.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12 and result.day >= 1 and result.day <= 31)`

### `local_date_plus_months(d: LocalDate, delta_months: int) -> LocalDate`

Adds signed `delta_months` to `d`, clamping `day` to `days_in_month(target_year, target_month)`
(e.g., `2024-01-31 + 1m -> 2024-02-29`, `2025-01-31 + 1m -> 2025-02-28`).

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12 and result.day >= 1 and result.day <= 31)`

### `local_date_plus_years(d: LocalDate, delta_years: int) -> LocalDate`

Adds signed `delta_years` to `d`, clamping `Feb 29` to `Feb 28` on non-leap target years.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12 and result.day >= 1 and result.day <= 31)`

### `local_date_days_between(a: LocalDate, b: LocalDate) -> int`

Returns exact signed calendar days from `a` to `b` (`to_epoch_days(b) - to_epoch_days(a)`).

- Returns `((not a.ok or not b.ok) implies result == 0) and ((a.ok and b.ok and a.year == 1970 and a.month == 1 and a.day == 1 and b.year == 1970 and b.month == 1 and b.day == 2) implies result == 1) and result >= -5000000 and result <= 5000000`

### `local_date_quarter(d: LocalDate) -> int`

Returns calendar quarter `1..=4`, or `0` if `d` is invalid.

- Returns `(not d.ok implies result == 0) and result >= 0 and result <= 4 and ((d.ok and d.month >= 1 and d.month <= 3) implies result == 1) and ((d.ok and d.month >= 10 and d.month <= 12) implies result == 4)`

### `local_date_start_of_month(d: LocalDate) -> LocalDate`

Returns the first day of `d`'s month (`YYYY-MM-01`).

- Returns `(not result.ok) or (result.day == 1 and result.month == d.month and result.year == d.year)`

### `local_date_end_of_month(d: LocalDate) -> LocalDate`

Returns the last day of `d`'s month (`28`, `29`, `30`, or `31`).

- Returns `(not result.ok) or (result.day >= 28 and result.day <= 31 and result.month == d.month and result.year == d.year)`

### `local_date_start_of_quarter(d: LocalDate) -> LocalDate`

Returns the first day of `d`'s calendar quarter (`Jan 1`, `Apr 1`, `Jul 1`, or `Oct 1`).

- Returns `(not result.ok) or (result.day == 1 and (result.month == 1 or result.month == 4 or result.month == 7 or result.month == 10))`

### `local_date_end_of_quarter(d: LocalDate) -> LocalDate`

Returns the last day of `d`'s calendar quarter (`Mar 31`, `Jun 30`, `Sep 30`, or `Dec 31`).

- Returns `(not result.ok) or (result.day >= 30 and result.day <= 31 and (result.month == 3 or result.month == 6 or result.month == 9 or result.month == 12))`

### `local_date_start_of_year(d: LocalDate) -> LocalDate`

Returns `YYYY-01-01` for `d`'s year.

- Returns `(not result.ok) or (result.month == 1 and result.day == 1 and result.year == d.year)`

### `local_date_end_of_year(d: LocalDate) -> LocalDate`

Returns `YYYY-12-31` for `d`'s year.

- Returns `(not result.ok) or (result.month == 12 and result.day == 31 and result.year == d.year)`

### `local_date_next_dow(d: LocalDate, target_dow: int) -> LocalDate`

Returns the first date strictly after `d` with day-of-week `target_dow` (`0..=6`).

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999)`

### `local_date_next_or_same_dow(d: LocalDate, target_dow: int) -> LocalDate`

Returns `d` if its day-of-week is `target_dow`, else the next date with `target_dow`.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999)`

### `local_date_prev_dow(d: LocalDate, target_dow: int) -> LocalDate`

Returns the most recent date strictly before `d` with day-of-week `target_dow` (`0..=6`).

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999)`

### `local_date_prev_or_same_dow(d: LocalDate, target_dow: int) -> LocalDate`

Returns `d` if its day-of-week is `target_dow`, else the previous date with `target_dow`.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999)`

### `local_date_nth_dow_in_month(year: int, month: int, target_dow: int, nth: int) -> LocalDate`

Returns the `nth` occurrence (`1..=5`) of `target_dow` (`0..=6`) in `(year, month)`, or the **last**
occurrence when `nth == -1` (e.g., Memorial Day = `(y, 5, DOW_MON, -1)`, Thanksgiving =
`(y, 11, DOW_THU, 4)`). Returns `ok = false` if no such occurrence exists.

- Returns `(not result.ok) or (result.year == year and result.month == month and result.day >= 1 and result.day <= 31)`

### `local_date_to_iso_week(d: LocalDate) -> IsoWeekDate`

Converts `d` to its ISO-8601 week date (`week_year`, `week` `1..=53`, `iso_dow` `1..=7`).

- Returns `(not result.ok) or (result.week >= 1 and result.week <= 53 and result.iso_dow >= 1 and result.iso_dow <= 7)`

### `local_date_from_iso_week(week_year: int, week: int, iso_dow: int) -> LocalDate`

Converts an ISO-8601 week date `(week_year, week, iso_dow)` back to a `LocalDate`, returning
`ok = false` if `week` does not exist in `week_year`.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999 and result.month >= 1 and result.month <= 12)`

### `local_date_is_weekend(d: LocalDate) -> bool`

Returns `true` iff `d` is valid and falls on Saturday or Sunday.

- Returns `((not d.ok) implies (not result)) and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 3) implies result)`

### `local_date_is_weekday(d: LocalDate) -> bool`

Returns `true` iff `d` is valid and falls on Monday through Friday.

- Returns `((not d.ok) implies (not result)) and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 1) implies result)`

### `local_date_is_business_day(d: LocalDate, holidays_nl: bytes) -> bool`

Returns `true` iff `d` is a weekday and its `YYYY-MM-DD` date does not appear as a line in
newline-delimited `holidays_nl`.

- Returns `((not d.ok) implies (not result)) and ((d.ok and d.year == 1970 and d.month == 1 and d.day == 1 and len(holidays_nl) == 0) implies result)`

### `local_date_add_business_days(d: LocalDate, delta: int, holidays_nl: bytes) -> LocalDate`

Advances (or rewinds when `delta < 0`) `d` by `delta` business days, skipping weekends and any
`YYYY-MM-DD` lines in `holidays_nl`.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999)`

### `local_date_business_days_between(a: LocalDate, b: LocalDate, holidays_nl: bytes) -> int`

Counts signed business days in `[a, b)` (when `a <= b`) or negated `(b, a]` (when `a > b`),
skipping weekends and any `YYYY-MM-DD` lines in `holidays_nl`.

- Returns `((not a.ok or not b.ok) implies result == 0) and ((a.ok and b.ok and a.year == 1970 and a.month == 1 and a.day == 1 and b.year == 1970 and b.month == 1 and b.day == 2 and len(holidays_nl) == 0) implies result == 1) and result >= -50000 and result <= 50000`

### `local_time_new(hour: int, minute: int, second: int, nanos: int) -> LocalTime`

Constructs a validated wall-clock `LocalTime` (`0..=23`, `0..=59`, `0..=59`, `0..=999_999_999`).

- Returns `(not result.ok) or (result.hour >= 0 and result.hour <= 23 and result.minute >= 0 and result.minute <= 59 and result.second >= 0 and result.second <= 59 and result.nanos >= 0 and result.nanos < 1000000000)`

### `local_time_midnight() -> LocalTime`

Returns `00:00:00`.

- Returns `result.ok and result.hour == 0 and result.minute == 0 and result.second == 0 and result.nanos == 0`

### `local_time_noon() -> LocalTime`

Returns `12:00:00`.

- Returns `result.ok and result.hour == 12 and result.minute == 0 and result.second == 0 and result.nanos == 0`

### `local_time_to_nanos_of_day(t: LocalTime) -> int`

Returns nanoseconds since midnight (`0..86_400_000_000_000`) for valid `t`.

- Returns `(not t.ok implies result == 0) and ((t.ok and t.hour == 1 and t.minute == 0 and t.second == 0 and t.nanos == 0) implies result == 3600000000000) and result >= 0 and result < 86400000000000`

### `local_time_from_nanos_of_day(ns: int) -> LocalTime`

Constructs a `LocalTime` from nanoseconds since midnight (invalid outside `0..86_400_000_000_000`).

- Returns `(not result.ok) or (result.hour >= 0 and result.hour <= 23 and result.minute >= 0 and result.minute <= 59 and result.second >= 0 and result.second <= 59 and result.nanos >= 0 and result.nanos < 1000000000)`

### `local_time_parse(s: bytes) -> LocalTime`

Parses `HH:MM`, `HH:MM:SS`, or `HH:MM:SS.f{1..9}` into a `LocalTime`.

- Returns `(not result.ok) or (result.hour >= 0 and result.hour <= 23 and result.minute >= 0 and result.minute <= 59 and result.second >= 0 and result.second <= 59)`

### `local_time_format(t: LocalTime) -> bytes`

Formats a valid `LocalTime` as `HH:MM:SS[.fff...]`, or `""` if invalid.

- Returns `(not t.ok implies len(result) == 0) and ((t.ok and t.hour >= 0 and t.hour <= 23 and t.minute >= 0 and t.minute <= 59 and t.second >= 0 and t.second <= 59 and t.nanos >= 0 and t.nanos < 1000000000) implies len(result) >= 8) and (len(result) == 0 or len(result) >= 8)`

### `local_time_cmp(a: LocalTime, b: LocalTime) -> int`

Compares two `LocalTime` values, returning `-1`, `0`, or `1`.

- Returns `result >= -1 and result <= 1 and (a.hour < b.hour implies result == -1) and (a.hour > b.hour implies result == 1)`

### `local_time_plus_secs(t: LocalTime, delta_secs: int) -> LocalTime`

Shifts `t` by `delta_secs` wrapping modulo 24 hours while preserving `t.nanos`.

- Returns `(not result.ok) or (result.hour >= 0 and result.hour <= 23 and result.minute >= 0 and result.minute <= 59 and result.second >= 0 and result.second <= 59)`

### `local_dt_new(date: LocalDate, time: LocalTime) -> LocalDateTime`

Combines a `LocalDate` and `LocalTime` into a `LocalDateTime`.

- Returns `result.ok == (date.ok and time.ok) and ((not result.ok) or (result.date.ok and result.time.ok))`

### `local_dt_from_parts(year: int, month: int, day: int, hour: int, minute: int, second: int, nanos: int) -> LocalDateTime`

Constructs a validated `LocalDateTime` directly from civil fields.

- Returns `(not result.ok) or (result.date.ok and result.time.ok)`

### `local_dt_parse(s: bytes) -> LocalDateTime`

Parses `YYYY-MM-DD[T|t| ]HH:MM[:SS[.f{1..9}]]` into a `LocalDateTime`.

- Returns `(not result.ok) or (result.date.ok and result.time.ok)`

### `local_dt_format(ldt: LocalDateTime) -> bytes`

Formats a valid `LocalDateTime` as `YYYY-MM-DDTHH:MM:SS[.fff...]`, or `""` if invalid.

- Returns `(not ldt.ok implies len(result) == 0) and ((ldt.ok and ldt.date.ok and ldt.time.ok and ldt.date.year >= 1 and ldt.date.year <= 9999 and ldt.date.month >= 1 and ldt.date.month <= 12 and ldt.date.day >= 1 and ldt.date.day <= 31 and ldt.time.hour >= 0 and ldt.time.hour <= 23 and ldt.time.minute >= 0 and ldt.time.minute <= 59 and ldt.time.second >= 0 and ldt.time.second <= 59 and ldt.time.nanos >= 0 and ldt.time.nanos < 1000000000) implies len(result) >= 19) and (len(result) == 0 or len(result) >= 19)`

### `local_dt_cmp(a: LocalDateTime, b: LocalDateTime) -> int`

Compares two `LocalDateTime` values, returning `-1`, `0`, or `1`.

- Returns `result >= -1 and result <= 1 and (a.date.year < b.date.year implies result == -1) and (a.date.year > b.date.year implies result == 1)`

### `local_dt_plus_duration(ldt: LocalDateTime, dur: ext/time/instant::Duration) -> LocalDateTime`

Adds physical `Duration` `dur` to civil `LocalDateTime` `ldt` (carrying across midnight/days).

- Returns `(not result.ok) or (result.date.ok and result.time.ok)`

### `local_dt_plus_months(ldt: LocalDateTime, delta_months: int) -> LocalDateTime`

Adds signed `delta_months` to `ldt.date` (clamping end-of-month) while preserving `ldt.time`.

- Returns `(not result.ok) or (result.date.ok and result.time.ok)`

### `local_dt_plus_years(ldt: LocalDateTime, delta_years: int) -> LocalDateTime`

Adds signed `delta_years` to `ldt.date` (clamping Feb 29 -> Feb 28) while preserving `ldt.time`.

- Returns `(not result.ok) or (result.date.ok and result.time.ok)`

### `period_from_ymd(years: int, months: int, days: int) -> Period`

Constructs a calendar date `Period` with zero time units.

- Returns `result.ok and result.years == years and result.months == months and result.days == days`

### `period_between_dates(start: LocalDate, end: LocalDate) -> Period`

Computes exact NodaTime-style calendar `Period { years, months, days }` between `start` and `end`
(e.g., exact age or billing span, handling leap years and negative intervals).

- Returns `result.ok == (start.ok and end.ok)`

### `local_date_plus_period(d: LocalDate, p: Period) -> LocalDate`

Applies `p.years`, `p.months`, and `p.days` in canonical order (`years -> months -> days`) to `d`.

- Returns `(not result.ok) or (result.year >= 1 and result.year <= 9999)`

### `local_dt_plus_period(ldt: LocalDateTime, p: Period) -> LocalDateTime`

Applies calendar units (`years`, `months`, `days`) then time units (`hours`, `minutes`, `seconds`,
`nanos`) of `p` to `ldt`.

- Returns `(not result.ok) or (result.date.ok and result.time.ok)`

### `period_format_iso(p: Period) -> bytes`

Formats `p` as an ISO-8601 period string (e.g., `P1Y2M3D`, `P1M2DT3H4M5S`, `P0D`).

- Returns `len(result) >= 3`

### `period_parse_iso(s: bytes) -> Period`

Parses an ISO-8601 period string (`[+-]?P([n]Y)?([n]M)?([n]W)?([n]D)?(T([n]H)?([n]M)?([n]S)?)?`).

- Returns `(len(s) < 3) implies (not result.ok)`

### `date_interval_new(start: LocalDate, end: LocalDate) -> DateInterval`

Constructs an inclusive civil date range `[start, end]` (`ok = true` iff both valid and `start <= end`).

- Returns `(not result.ok) or (result.start.ok and result.end.ok)`

### `date_interval_length_days(di: DateInterval) -> int`

Returns inclusive day count `days_between(start, end) + 1`, or `0` if invalid.

- Returns `(not di.ok implies result == 0) and ((di.ok and di.start.ok and di.end.ok and di.start.year == 1970 and di.start.month == 1 and di.start.day == 1 and di.end.year == 1970 and di.end.month == 1 and di.end.day == 2) implies result == 2) and result >= 0`

### `date_interval_contains(di: DateInterval, d: LocalDate) -> bool`

Returns `true` iff `di` and `d` are valid and `di.start <= d <= di.end`.

- Returns `((not di.ok or not d.ok) implies not result) and ((di.ok and d.ok and d.year > di.start.year and d.year < di.end.year) implies result)`

### `date_interval_overlaps(a: DateInterval, b: DateInterval) -> bool`

Returns `true` iff valid inclusive ranges `a` and `b` share at least one calendar day.

- Returns `((not a.ok or not b.ok) implies not result) and ((a.ok and b.ok and a.start.year < b.end.year and b.start.year < a.end.year) implies result)`

### `date_interval_intersection(a: DateInterval, b: DateInterval) -> DateInterval`

Returns the overlapping inclusive `DateInterval` of `a` and `b`, or `ok = false` if disjoint/invalid.

- Returns `(not result.ok) or (a.ok and b.ok)`
