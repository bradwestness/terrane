# ext/host/cron

Pure, Z3-verified standard 5-field **cron expression** parser (`minute hour dom month dow`),
presets (`@hourly`, `@daily`, `@weekly`, `@monthly`, `@yearly`), O(1) bitmask matching, and
deterministic next-fire UTC timestamp evaluation (`Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `cron_parse(expr: bytes) -> CronExpr`

Parses a standard 5-field cron expression (`minute hour dom month dow`) supporting `*`, `*/step`,
`N`, `A-B`, `A-B/step`, and comma lists, plus `@hourly`, `@daily`, `@weekly`, `@monthly`, `@yearly`.
Returns `ok = false` on malformed syntax or out-of-range field values.

### `cron_is_valid(c: CronExpr) -> bool`

Returns `true` iff `c` parsed cleanly.

### `cron_matches(c: CronExpr, unix_secs: int) -> bool`

Returns `true` iff UTC instant `unix_secs` matches all 5 fields of `c`.

### `cron_next_after(c: CronExpr, after_unix_secs: int) -> int`

Computes the earliest UTC epoch second strictly greater than `after_unix_secs` (aligned to `:00`
seconds) that matches `c` within the next 4 years, or `-1` if `c` is invalid or unsatisfiable.

### `cron_matches_tz(c: CronExpr, tz_id: bytes, unix_secs: int) -> bool`

Returns `true` iff `tz_id` is a valid IANA timezone identifier (rejecting bare numeric offsets such
as `"-06:00"`) and UTC instant `unix_secs` projected into `tz_id` matches all 5 fields of `c`.

- Unchecked: `projects UTC instant through std/time/datetime::iana_offset_secs; covered by ext/weir/tests/weir_v1_2_suite`

### `cron_next_after_tz(c: CronExpr, tz_id: bytes, after_unix_secs: int) -> int`

Computes the earliest UTC epoch second strictly greater than `after_unix_secs` (aligned to `:00`
seconds) whose local wall-clock time in IANA timezone `tz_id` matches `c` across DST transitions
within the next 4 years, or `-1` if `c` or `tz_id` is invalid or unsatisfiable.

- Unchecked: `bounded DST-safe IANA cron search; covered by ext/weir/tests/weir_v1_2_suite`
