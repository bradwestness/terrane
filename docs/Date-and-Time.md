# Date & Time (`ext/time`)

`ext/time` is Terrane's NodaTime-inspired, Z3-verified date and time library built on `std/time/{clock,datetime}`. It separates physical timeline instants, wall-clock civil calendar dates, and IANA timezone projections into distinct, un-mixable types — and enforces the core NodaTime storage discipline: **store timezone-aware timestamps as UTC `Instant` + IANA `tz_id` (RFC 9557), never as bare UTC + numeric offset**.

## Choosing the Right Type

| Use Case | Terrane Type | Canonical Serialization | Why |
| --- | --- | --- | --- |
| Past event logs, audit trails, cache expiry | `ext/time/instant::Instant` | RFC 3339 UTC (`2026-12-30T14:20:00Z`) | Unambiguous point on the universal timeline |
| Fixed elapsed time, timeouts, SLAs | `ext/time/instant::Duration` | ISO-8601 (`PT1H30M`, `-PT0.5S`) | Physical seconds + nanoseconds (`0 <= nanos < 1e9`) |
| Birthdays, billing cycles, holidays | `ext/time/civil::LocalDate` | ISO-8601 (`2026-12-30`) | Calendar date with no timezone shift bugs |
| Wall-clock time of day | `ext/time/civil::LocalTime` | ISO-8601 (`08:20:00`) | Pure time of day (`00:00:00..23:59:59.999999999`) |
| Future meetings, recurring local schedules | `ext/time/zone::ZonedDateTime` | RFC 9557 (`2026-03-08T09:00:00-05:00[America/Chicago]`) | Anchored on `(Instant, tz_id)` — offset derived dynamically from IANA rules |
| Calendar differences & human spans | `ext/time/civil::Period` | ISO-8601 (`P1Y2M3DT4H`) | Years, months, days, and time units |
| Half-open timeline spans / inclusive date spans | `Interval` / `DateInterval` | — | Z3-verified `start <= end` with `contains`, `overlaps`, `intersection` |

> [!IMPORTANT]
> Never store recurring or future user-facing timestamps as bare `UTC + fixed offset` (like `2026-03-08T09:00:00-06:00`). Offsets do not encode DST transitions or future timezone rule updates. `ext/time/zone::zone_is_iana_id` explicitly rejects bare numeric offsets (`-06:00`, `+02:00`), and `zdt_parse_iso` requires a bracketed IANA `[tz_id]`.

## Modules & Least-Privilege Capabilities

All four core modules require **`Only: alloc`** (no `clock` capability needed), so pure domain logic and deterministic tests stay 100% reproducible:

- **`ext/time/instant`** (`Only: alloc`): `Duration`, `Instant`, `Interval`, ISO-8601 duration and RFC 3339 codecs.
- **`ext/time/civil`** (`Only: alloc`): `LocalDate`, `LocalTime`, `LocalDateTime`, `Period`, `IsoWeekDate`, `DateInterval`, end-of-month clamped `plus_months` / `plus_years`, quarter/weekday/nth-in-month adjusters, ISO-8601 weeks, and business-day math with optional holiday lists.
- **`ext/time/zone`** (`Only: alloc`): `ZonedDateTime`, `LocalMapping`, `zone_is_iana_id`, explicit DST spring-forward gap & fall-back ambiguity resolvers (`RESOLVE_STRICT`, `RESOLVE_LENIENT`, `RESOLVE_EARLIER`, `RESOLVE_LATER`), DST-preserving civil math (`zdt_plus_days`, `zdt_plus_months`), physical `zdt_plus_duration`, and RFC 9557 (`zdt_format_iso` / `zdt_parse_iso`).
- **`ext/time/format`** (`Only: alloc`): LDML pattern formatting (`format_local_pattern`, `format_zoned_pattern`), `format_rfc2822`, `format_rfc9110`, and `format_relative`.
- **`ext/time/system_clock`** (`Only: alloc, clock`): Opt-in `SystemClock` bridge (`clock_now_instant`, `clock_now_in_zone`, `clock_today_in_zone`) for runtime code that holds the `clock` capability.

## Examples

### Calendar Math, Adjusters & Business Days

```lisp
(use ext/time/civil as civ)

; End-of-month clamped calendar math (no day overflow bugs)
(let jan31 (call civ::local_date_parse "2024-01-31"))
(let feb29 (call civ::local_date_plus_months jan31 1))       ; 2024-02-29
(let feb28 (call civ::local_date_plus_years feb29 1))        ; 2025-02-28

; Nth / last weekday in month (Memorial Day & Thanksgiving)
(let memorial_day (call civ::local_date_nth_dow_in_month 2026 5 civ::DOW_MON -1)) ; 2026-05-25
(let thanksgiving (call civ::local_date_nth_dow_in_month 2026 11 civ::DOW_THU 4)) ; 2026-11-26

; Business-day scheduling skipping weekends + custom holiday list
(let holidays "2026-07-03\n2026-12-25\n")
(let due (call civ::local_date_add_business_days (call civ::local_date_parse "2026-07-02") 2 holidays)) ; 2026-07-07
```

### DST Gaps, Ambiguity & Civil vs. Physical Arithmetic

```lisp
(use ext/time/instant as inst)
(use ext/time/civil as civ)
(use ext/time/zone as zn)

; Spring-forward DST gap (2026-03-08 02:30 never existed in America/Chicago)
(let gap_ldt (call civ::local_dt_parse "2026-03-08T02:30:00"))
(let strict_z (call zn::zone_at_strictly gap_ldt "America/Chicago"))   ; ok = false
(let lenient_z (call zn::zone_at_leniently gap_ldt "America/Chicago")) ; 2026-03-08T03:00:00-05:00[America/Chicago]

; Fall-back DST ambiguity (2026-11-01 01:30 happened twice: -05:00 CDT and -06:00 CST)
(let amb_ldt (call civ::local_dt_parse "2026-11-01T01:30:00"))
(let first_occurrence (call zn::zone_resolve_local amb_ldt "America/Chicago" zn::RESOLVE_EARLIER))
(let second_occurrence (call zn::zone_resolve_local amb_ldt "America/Chicago" zn::RESOLVE_LATER))

; Civil +1 day preserves 09:00 local wall-clock time (23 elapsed hours across spring-forward)
(let mar7 (call zn::zone_at_strictly (call civ::local_dt_parse "2026-03-07T09:00:00") "America/Chicago"))
(let mar8_meeting (call zn::zdt_plus_days mar7 1 zn::RESOLVE_LENIENT))          ; 09:00-05:00[America/Chicago]
; Physical +24h shifts by exactly 86,400 seconds (10:00 local wall-clock time)
(let mar8_exact24h (call zn::zdt_plus_duration mar7 (call inst::duration_from_days 1))) ; 10:00-05:00[America/Chicago]
```

### Pattern, RFC 2822, RFC 9110 & Relative Formatting

```lisp
(use ext/time/format as fmt)

(let nice (call fmt::format_zoned_pattern mar8_meeting "dddd, MMMM d, yyyy 'at' h:mm tt zzz VV"))
; "Sunday, March 8, 2026 at 9:00 AM -05:00 America/Chicago"
(let email_hdr (call fmt::format_rfc2822 mar8_meeting))
(let http_hdr  (call fmt::format_rfc9110 (get mar8_meeting instant)))
```
