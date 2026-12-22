# std/time/tests/mono_clock_suite

Native test suite for `std/time/clock` monotonic timers (`mono_ns`, `mono_ms`, `mono_elapsed_ns`,
`mono_elapsed_ms`, `mono_deadline_reached`).

## Permissions
- Only: `clock`

## Dependencies
- `std/time` (allow: `clock`)

## Limits
- Overflow: checked

## Tests

### `test_monotonic_clock_progress() -> bool`

Verifies `mono_ns` and `mono_ms` advance monotonically across `sleep_ms(25)` and satisfy
`mono_elapsed_ns`, `mono_elapsed_ms`, and `mono_deadline_reached`.
