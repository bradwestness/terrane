# ext/resilience/backoff

Z3-verified retry classification, overflow-safe exponential backoff caps, AWS-style full-jitter
delay calculation (`std/rand/prng`), RFC 9110 `Retry-After` delta-seconds parsing, and bounded
sleep (`std/time/clock`).

## Constants
- `MAX_BACKOFF_MS = 300000`
- `MAX_ATTEMPTS = 16`

## Permissions
- Only: `alloc, clock, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/rand` (allow: `rng`)
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 8 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked

## Guidance
- Use `retry_with(max_attempts, base_ms, max_ms, op)` or `compute_retry_delay_ms` (honoring `Retry-After` headers with full jitter) instead of fixed-sleep retry loops.

## Behavior

### `should_retry_http(status: int, retry_500: bool) -> bool`

Policy classifier returning `true` for transport errors (`0`), `408`, `429`, `502`, `503`, `504`,
and optionally `500` when `retry_500` is `true` (e.g. idempotent `GET` requests).

| status | retry_500 | returns |
| --- | --- | --- |
| 0 | false | true |
| 200 | true | false |
| 400 | true | false |
| 404 | true | false |
| 408 | false | true |
| 429 | false | true |
| 500 | false | false |
| 500 | true | true |
| 502 | false | true |
| 503 | false | true |
| 504 | false | true |

### `exp_backoff_cap(attempt: int, base_ms: int, max_ms: int) -> int`

Computes the overflow-safe exponential backoff ceiling `min(max_ms, base_ms * 2^attempt)`.

- Given `0 <= attempt <= 32 and 1 <= base_ms <= 300000 and base_ms <= max_ms <= 300000`
- Returns `base_ms <= result <= max_ms`

| attempt | base_ms | max_ms | returns |
| --- | --- | --- | --- |
| 0 | 100 | 5000 | 100 |
| 1 | 100 | 5000 | 200 |
| 3 | 100 | 5000 | 800 |
| 10 | 100 | 5000 | 5000 |

### `parse_retry_after_ms(header_val: bytes, max_ms: int) -> int`

Parses an RFC 9110 `Retry-After` delta-seconds header value into milliseconds clamped to
`[0, max_ms]`, or returns `-1` if empty, negative, or non-integer (e.g. HTTP-date).

- Given `0 <= max_ms <= 300000`
- Returns `-1 <= result <= max_ms`

| header_val | max_ms | returns |
| --- | --- | --- |
| "0" | 10000 | 0 |
| "2" | 10000 | 2000 |
| " 15 " | 10000 | 10000 |
| "999999" | 30000 | 30000 |
| "-5" | 10000 | -1 |
| "Wed, 21 Oct 2026 07:28:00 GMT" | 10000 | -1 |
| "" | 10000 | -1 |

### `full_jitter_delay_ms(attempt: int, base_ms: int, max_ms: int) -> int`

Draws an AWS-style full-jitter backoff delay uniformly from `[0, exp_backoff_cap(attempt, base_ms, max_ms)]`
using `std/rand/prng::next_bounded`.

- Given `0 <= attempt <= 32 and 1 <= base_ms <= 300000 and base_ms <= max_ms <= 300000`
- Returns `0 <= result <= max_ms`

### `compute_retry_delay_ms(attempt: int, base_ms: int, max_ms: int, retry_after_hdr: bytes) -> int`

Returns `parse_retry_after_ms(retry_after_hdr, max_ms)` when present and valid (`>= 0`), otherwise
draws `full_jitter_delay_ms(attempt, base_ms, max_ms)`.

- Given `0 <= attempt <= 32 and 1 <= base_ms <= 300000 and base_ms <= max_ms <= 300000`
- Returns `0 <= result <= max_ms`

### `sleep_backoff_ms(delay_ms: int) -> unit`

Sleeps for `delay_ms` (clamped to `[0, MAX_BACKOFF_MS]`) via `std/time/clock::sleep_ms`.

### `retry_with(max_attempts: int, base_ms: int, max_ms: int, op: RetryOp) -> int`

Invokes closure `op(attempt)` up to `max_attempts` times (clamped to `1..=MAX_ATTEMPTS`),
returning immediately on the first non-negative result (`>= 0`). Between failed attempts (`< 0`),
sleeps for a full-jitter exponential backoff delay in `[0, exp_backoff_cap(attempt, base_ms, max_ms)]`.
