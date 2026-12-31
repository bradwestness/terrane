# ext/log/tests/log_v1_2_suite

Native test suite for `ext/log/sampler` (`LogSampler` duplicate-error suppression and
`ScopedFields` child-logger JSON/trace merging).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)
- `ext/log` (allow: `alloc`)

## Tests

### `test_log_sampler_and_scoped_fields() -> bool`
Verifies `LogSampler` per-key rate limiting, duplicate suppression counting, window rollover recovery, and `ScopedFields` JSON escaping + merge with per-call fields.
