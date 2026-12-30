# ext/time/instant

Pure, Z3-verified (`Only: alloc`) timeline primitives: `Duration` (canonical normalized physical
elapsed time), `Instant` (nanosecond point on the UTC timeline), and `Interval` (half-open
`[start, end)` timeline span with Z3-proved `start <= end`), plus ISO-8601 duration and RFC 3339
parsing and formatting.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc`)

## Constants
- `NANOS_PER_SEC = 1000000000`
- `SECS_PER_MIN = 60`
- `SECS_PER_HOUR = 3600`
- `SECS_PER_DAY = 86400`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Use `Duration` for fixed physical elapsed time (timeouts, latencies, spans) and `Instant` for unambiguous UTC timestamps.
- Use `ext/time/civil::Period` for human calendar arithmetic (months, years, business days).

## Behavior

### `duration_zero() -> Duration`

Returns the zero duration (`secs = 0, nanos = 0`).

- Returns `result.secs == 0 and result.nanos == 0`

### `duration_from_parts(secs: int, nanos: int) -> Duration`

Normalizes `(secs, nanos)` into canonical Euclidean `Duration` with `0 <= result.nanos < 1_000_000_000`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `duration_from_nanos(ns: int) -> Duration`

Constructs a canonical `Duration` from signed nanoseconds `ns`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `duration_from_millis(ms: int) -> Duration`

Constructs a canonical `Duration` from signed milliseconds `ms`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `duration_from_secs(s: int) -> Duration`

Constructs a canonical `Duration` from whole seconds `s`.

- Returns `result.nanos == 0`

### `duration_from_mins(m: int) -> Duration`

Constructs a canonical `Duration` from whole minutes `m`.

- Returns `result.nanos == 0`

### `duration_from_hours(h: int) -> Duration`

Constructs a canonical `Duration` from whole hours `h`.

- Returns `result.nanos == 0`

### `duration_from_days(d: int) -> Duration`

Constructs a canonical `Duration` from whole 24-hour physical days (`d * 86400` seconds).

- Returns `result.nanos == 0`

### `duration_add(a: Duration, b: Duration) -> Duration`

Adds two durations, returning a canonical `Duration`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `duration_sub(a: Duration, b: Duration) -> Duration`

Subtracts `b` from `a`, returning a canonical `Duration`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `duration_neg(d: Duration) -> Duration`

Negates `d`, returning a canonical `Duration`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `duration_abs(d: Duration) -> Duration`

Returns the non-negative magnitude of `d`.

- Returns `result.secs >= 0 and result.nanos >= 0 and result.nanos < 1000000000`

### `duration_scale(d: Duration, factor: int) -> Duration`

Multiplies `d` by signed integer `factor`, returning a canonical `Duration`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `duration_cmp(a: Duration, b: Duration) -> int`

Compares `a` and `b`, returning `-1` (`a < b`), `0` (`a == b`), or `1` (`a > b`).

- Returns `result >= -1 and result <= 1 and (a.secs < b.secs implies result == -1) and (a.secs > b.secs implies result == 1)`

### `duration_total_secs(d: Duration) -> int`

Returns whole seconds truncated toward zero for `d`.

- Returns `result >= -4000000000000 and result <= 4000000000000 and ((d.secs >= 0 and d.secs <= 4000000000000) implies result == d.secs)`

### `duration_total_millis(d: Duration) -> int`

Returns whole milliseconds truncated toward zero for `d`.

- Returns `result >= -4000000000000999 and result <= 4000000000000999 and ((d.secs >= 0 and d.secs <= 1000000 and d.nanos == 0) implies result == d.secs * 1000)`

### `duration_format_iso(d: Duration) -> bytes`

Formats `d` as an ISO-8601 duration string (`PT0S`, `PT1H30M`, `-PT0.5S`, `P2DT3H4M5.123S`).

- Returns `len(result) >= 4`

### `duration_parse_iso(s: bytes) -> DurationResult`

Parses an ISO-8601 time/day duration (`[+-]?P([n]D)?(T([n]H)?([n]M)?([n][.frac]S)?)?`),
returning `DurationResult { ok, value }`.

- Returns `result.value.nanos >= 0 and result.value.nanos < 1000000000`

### `instant_epoch() -> Instant`

Returns the Unix epoch `1970-01-01T00:00:00Z`.

- Returns `result.ok and result.unix_secs == 0 and result.nanos == 0`

### `instant_from_parts(unix_secs: int, nanos: int) -> Instant`

Constructs a canonical valid `Instant` from `(unix_secs, nanos)`.

- Returns `result.ok and result.nanos >= 0 and result.nanos < 1000000000`

### `instant_from_unix_secs(s: int) -> Instant`

Constructs an `Instant` from whole Unix epoch seconds `s`.

- Returns `result.ok and result.nanos == 0`

### `instant_from_unix_ms(ms: int) -> Instant`

Constructs an `Instant` from signed Unix epoch milliseconds `ms`.

- Returns `result.ok and result.nanos >= 0 and result.nanos < 1000000000`

### `instant_from_unix_ns(ns: int) -> Instant`

Constructs an `Instant` from signed Unix epoch nanoseconds `ns`.

- Returns `result.ok and result.nanos >= 0 and result.nanos < 1000000000`

### `instant_plus(inst: Instant, dur: Duration) -> Instant`

Shifts `inst` forward by physical `Duration` `dur`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `instant_minus(inst: Instant, dur: Duration) -> Instant`

Shifts `inst` backward by physical `Duration` `dur`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `instant_diff(a: Instant, b: Instant) -> Duration`

Returns the signed elapsed physical `Duration` `a - b`.

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `instant_cmp(a: Instant, b: Instant) -> int`

Compares two `Instant` values, returning `-1`, `0`, or `1`.

- Returns `result >= -1 and result <= 1 and (a.unix_secs < b.unix_secs implies result == -1) and (a.unix_secs > b.unix_secs implies result == 1)`

### `instant_to_rfc3339(inst: Instant) -> bytes`

Formats `inst` as canonical UTC RFC 3339 (`YYYY-MM-DDTHH:MM:SS[.fff...]Z`), or `""` if invalid.

- Returns `(not inst.ok implies len(result) == 0) and (inst.ok implies len(result) >= 20)`

### `instant_parse_rfc3339(s: bytes) -> Instant`

Parses an RFC 3339 timestamp string into a UTC `Instant` (`ok = false` on invalid input).

- Returns `result.nanos >= 0 and result.nanos < 1000000000`

### `interval_new(start: Instant, end: Instant) -> Interval`

Constructs a half-open timeline interval `[start, end)` (`ok = true` iff both endpoints are valid
and `start <= end`).

- Returns `(not result.ok) or (result.start.ok and result.end.ok)`

### `interval_duration(iv: Interval) -> Duration`

Returns `end - start` for a valid `Interval`, or `duration_zero()` if invalid.

- Returns `result.secs >= 0 and result.nanos >= 0 and result.nanos < 1000000000`

### `interval_contains(iv: Interval, inst: Instant) -> bool`

Returns `true` iff `iv` and `inst` are valid and `iv.start <= inst < iv.end`.

- Returns `((not iv.ok or not inst.ok) implies not result) and ((iv.ok and inst.ok and inst.unix_secs > iv.start.unix_secs and inst.unix_secs < iv.end.unix_secs) implies result)`

### `interval_overlaps(a: Interval, b: Interval) -> bool`

Returns `true` iff valid half-open intervals `a` and `b` share at least one instant
(`a.start < b.end and b.start < a.end`).

- Returns `((not a.ok or not b.ok) implies not result) and ((a.ok and b.ok and a.start.unix_secs < b.end.unix_secs and b.start.unix_secs < a.end.unix_secs) implies result)`

### `interval_intersection(a: Interval, b: Interval) -> Interval`

Returns the overlapping half-open `Interval` of `a` and `b`, or `ok = false` if disjoint/invalid.

- Returns `(not result.ok) or (a.ok and b.ok)`
