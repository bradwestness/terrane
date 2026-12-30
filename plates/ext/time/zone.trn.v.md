# ext/time/zone

Pure, Z3-verified (`Only: alloc`) NodaTime-style timezone engine (`ZonedDateTime`, `LocalMapping`)
anchored on **UTC `Instant` + IANA `tz_id`** (never bare fixed offsets). Supports explicit DST
spring-forward gap and fall-back ambiguity resolution (`RESOLVE_STRICT`, `RESOLVE_LENIENT`,
`RESOLVE_EARLIER`, `RESOLVE_LATER`), DST-preserving civil arithmetic (`zdt_plus_days`,
`zdt_plus_months`), physical duration shifting (`zdt_plus_duration`), and RFC 9557 / IXDTF
(`YYYY-MM-DDTHH:MM:SS±HH:MM[IANA/Zone]`) parsing & formatting.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc`)
- `ext/time/instant` (allow: `alloc`)
- `ext/time/civil` (allow: `alloc`)

## Constants
- `LOCAL_UNAMBIGUOUS = 0`
- `LOCAL_AMBIGUOUS = 1`
- `LOCAL_SKIPPED = 2`
- `LOCAL_INVALID_TZ = 3`
- `RESOLVE_STRICT = 0`
- `RESOLVE_LENIENT = 1`
- `RESOLVE_EARLIER = 2`
- `RESOLVE_LATER = 3`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Store timezone-aware timestamps as **UTC `Instant` + IANA `tz_id`** (e.g., `"America/Chicago"`, `"Europe/London"`, `"UTC"`), serialized via RFC 9557 (`2026-03-08T03:00:00-05:00[America/Chicago]`) — never as bare UTC + fixed numeric offset, which breaks across DST transitions and timezone rule changes.
- Use `zone_is_iana_id` to validate stored timezone identifiers (accepting IANA zones like `"UTC"` and `"America/Chicago"` while rejecting bare fixed offsets like `"-06:00"`).
- Use `zone_at_strictly` when DST gaps or overlaps must be rejected, and `zone_at_leniently` for NodaTime's default lenient policy (earlier offset on fall-back overlap, start of interval after spring-forward gap).
- Use `zdt_plus_days` / `zdt_plus_months` to preserve local wall-clock time across DST transitions; use `zdt_plus_duration` for exact elapsed physical time.

## Behavior

### `zone_is_iana_id(tz_id: bytes) -> bool`

Returns `true` iff `tz_id` is a recognized IANA timezone identifier (such as `"UTC"`, `"GMT"`,
`"America/Chicago"`, `"Europe/London"`, `"Asia/Tokyo"`, `"Australia/Sydney"`, `"Etc/GMT+5"`),
explicitly rejecting bare numeric offsets like `"+02:00"` or `"-06:00"`.

| tz_id | returns |
| --- | --- |
| "UTC" | true |
| "America/Chicago" | true |
| "Europe/London" | true |
| "-06:00" | false |
| "+02:00" | false |
| "Mars/Olympus" | false |

### `instant_in_zone(inst: ext/time/instant::Instant, tz_id: bytes) -> ZonedDateTime`

Projects UTC `Instant` `inst` into IANA timezone `tz_id`, deriving `offset_secs` and local civil
date-time dynamically from `(tz_id, inst)` (`ok = false` if `inst` or `tz_id` is invalid).

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zone_map_local(ldt: ext/time/civil::LocalDateTime, tz_id: bytes) -> LocalMapping`

Maps civil `LocalDateTime` `ldt` into IANA timezone `tz_id`, classifying the result as
`LOCAL_UNAMBIGUOUS` (`earlier` holds the unique `ZonedDateTime`), `LOCAL_AMBIGUOUS` (fall-back
overlap: `earlier` and `later` hold the two valid instants), `LOCAL_SKIPPED` (spring-forward gap:
`gap_after` holds the exact start of the interval immediately after the gap), or
`LOCAL_INVALID_TZ`.

- Returns `result.status >= 0 and result.status <= 3`

### `zone_resolve_local(ldt: ext/time/civil::LocalDateTime, tz_id: bytes, policy: int) -> ZonedDateTime`

Resolves `ldt` in IANA timezone `tz_id` according to `policy` (`RESOLVE_STRICT`,
`RESOLVE_LENIENT`, `RESOLVE_EARLIER`, or `RESOLVE_LATER`).

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zone_at_strictly(ldt: ext/time/civil::LocalDateTime, tz_id: bytes) -> ZonedDateTime`

Resolves `ldt` in IANA timezone `tz_id` only when unambiguous (`ok = false` on DST gaps or overlaps).

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zone_at_leniently(ldt: ext/time/civil::LocalDateTime, tz_id: bytes) -> ZonedDateTime`

Resolves `ldt` in IANA timezone `tz_id` using NodaTime's lenient resolver (earlier instant on
fall-back ambiguity, start of post-gap interval on spring-forward gap).

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zdt_in_zone(zdt: ZonedDateTime, target_tz_id: bytes) -> ZonedDateTime`

Re-projects the same physical `Instant` of `zdt` into IANA timezone `target_tz_id`.

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zdt_plus_days(zdt: ZonedDateTime, delta_days: int, policy: int) -> ZonedDateTime`

Adds `delta_days` civil calendar days while preserving local wall-clock time across DST boundaries
using `policy`.

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zdt_plus_months(zdt: ZonedDateTime, delta_months: int, policy: int) -> ZonedDateTime`

Adds `delta_months` civil calendar months (clamping end-of-month) while preserving local wall-clock
time across DST boundaries using `policy`.

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zdt_plus_duration(zdt: ZonedDateTime, dur: ext/time/instant::Duration) -> ZonedDateTime`

Adds exact physical `Duration` `dur` to `zdt.instant` and projects back into `zdt.tz_id`.

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`

### `zdt_format_iso(zdt: ZonedDateTime) -> bytes`

Formats a valid `ZonedDateTime` in RFC 9557 / IXDTF format
(`YYYY-MM-DDTHH:MM:SS[.fff...](Z|±HH:MM)[tz_id]`), or `""` if invalid.

- Returns `(not zdt.ok implies len(result) == 0) and ((zdt.ok and zdt.local.ok and len(zdt.tz_id) > 0) implies len(result) >= 22)`

### `zdt_parse_iso(s: bytes) -> ZonedDateTime`

Strictly parses an RFC 9557 / IXDTF string (`YYYY-MM-DDTHH:MM:SS[.fff...](Z|±HH:MM)[tz_id]`),
requiring a valid IANA `[tz_id]` and verifying that the embedded offset matches `(tz_id, instant)`.

- Returns `(not result.ok) or (result.instant.ok and result.local.ok)`
