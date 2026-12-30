# ext/time/format

Pure, Z3-verified (`Only: alloc`) date/time pattern formatting (`yyyy`, `yy`, `MMMM`, `MMM`, `MM`,
`M`, `dddd`, `ddd`, `dd`, `d`, `HH`, `H`, `hh`, `h`, `mm`, `m`, `ss`, `s`, `fff`, `tt`, `zzz`,
`Z`, `VV`, and `'...'` literals), RFC 2822 email/RSS date formatting, RFC 9110 HTTP-date
formatting, and human-friendly relative time formatting.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `alloc`)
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

### `format_local_pattern(ldt: ext/time/civil::LocalDateTime, pattern: bytes) -> bytes`

Formats civil `LocalDateTime` `ldt` (no timezone or offset) using LDML / NodaTime pattern tokens
(`yyyy`, `yy`, `MMMM`, `MMM`, `MM`, `M`, `dddd`, `ddd`, `dd`, `d`, `HH`, `H`, `hh`, `h`, `mm`,
`m`, `ss`, `s`, `fff`, `tt`, and `'literal'`). Returns `""` if `ldt` is invalid.

- Returns `(not ldt.ok implies len(result) == 0) and ((ldt.ok and len(pattern) > 0) implies len(result) >= 1)`

### `format_zoned_pattern(zdt: ext/time/zone::ZonedDateTime, pattern: bytes) -> bytes`

Formats `ZonedDateTime` `zdt` (deriving offset & zone ID from `zdt`'s IANA timezone, never a loose
numeric offset) using all `format_local_pattern` tokens plus `zzz` (`-06:00` / `+00:00`), `Z`
(`Z` or `±HH:MM`), and `VV` (IANA `tz_id`, e.g., `America/Chicago`). Returns `""` if `zdt` is
invalid.

- Returns `(not zdt.ok implies len(result) == 0) and ((zdt.ok and zdt.local.ok and len(pattern) > 0) implies len(result) >= 1)`

### `format_rfc2822(zdt: ext/time/zone::ZonedDateTime) -> bytes`

Formats a valid `ZonedDateTime` as an RFC 2822 / RSS 2.0 date string
(`Wed, 30 Dec 2026 08:20:00 -0600`), or `""` if invalid.

- Returns `(not zdt.ok implies len(result) == 0) and ((zdt.ok and zdt.local.ok) implies len(result) >= 25)`

### `format_rfc9110(inst: ext/time/instant::Instant) -> bytes`

Formats a valid UTC `Instant` as an RFC 9110 IMF-fixdate HTTP header value
(`Wed, 30 Dec 2026 14:20:00 GMT`), or `""` if invalid.

- Returns `(not inst.ok implies len(result) == 0) and (inst.ok implies len(result) >= 29)`

### `format_relative(target: ext/time/instant::Instant, now: ext/time/instant::Instant) -> bytes`

Formats the human-friendly relative distance between `target` and `now` (`"just now"`,
`"5 minutes ago"`, `"in 2 hours"`, `"3 days ago"`, `"in 4 months"`, `"2 years ago"`), or `""` if
either instant is invalid.

- Returns `((not target.ok or not now.ok) implies len(result) == 0) and ((target.ok and now.ok) implies len(result) >= 6)`
