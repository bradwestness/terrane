# ext/resilience/breaker

Z3-verified 3-state Circuit Breaker (`CLOSED`, `OPEN`, `HALF_OPEN` with single-probe admission)
and millitoken-precision Token-Bucket Rate Limiter with formally proved state and token-capacity
invariants.

## Constants
- `STATE_CLOSED = 0`
- `STATE_OPEN = 1`
- `STATE_HALF_OPEN = 2`
- `ERR_REJECTED = -2`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 8 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked

## Invariants
- `CircuitBreaker`: `0 <= state <= 2 and 1 <= threshold <= 1000 and 0 <= failures <= threshold and 1 <= cooldown_ms <= 3600000 and open_until_ms >= 0`
- `TokenBucket`: `1000 <= cap_milli <= 1000000000 and 0 <= tokens_milli <= cap_milli and 1 <= rate_per_sec <= 1000000 and last_ms >= 0`

## Guidance
- Allocate `breaker_new` / `bucket_new` once outside `(arena_scope ...)` and guard outbound calls with `breaker_call` / `bucket_call` (or `ext/http/client::client_send_with_breaker`).

## Behavior

### `breaker_new(threshold: int, cooldown_ms: int) -> CircuitBreaker`

Creates a closed `CircuitBreaker` tripping after `threshold` consecutive failures (clamped to
`1..=1000`) and staying open for `cooldown_ms` milliseconds (clamped to `1..=3600000`).

- Returns `result.state == 0 and result.failures == 0 and not result.probe_in_flight`

### `breaker_state(cb: CircuitBreaker) -> int`

Returns the current circuit breaker state (`STATE_CLOSED = 0`, `STATE_OPEN = 1`, `STATE_HALF_OPEN = 2`).

- Returns `0 <= result <= 2`

### `breaker_allow(cb: CircuitBreaker, now_ms: int) -> bool`

Evaluates admission at timestamp `now_ms`: allows all calls when `CLOSED`, rejects calls while
`OPEN` before `open_until_ms`, transitions `OPEN -> HALF_OPEN` once `now_ms >= open_until_ms`,
and permits strictly one in-flight probe while `HALF_OPEN`.

### `breaker_on_success(cb: CircuitBreaker) -> unit`

Records a successful call, closing the circuit and resetting `failures = 0` and `probe_in_flight = false`.

- Returns `cb.state == 0 and cb.failures == 0 and not cb.probe_in_flight`

### `breaker_on_failure(cb: CircuitBreaker, now_ms: int) -> unit`

Records a failed call at `now_ms`: re-opens immediately from `HALF_OPEN`, or increments `failures`
in `CLOSED` and trips to `OPEN` for `cooldown_ms` once `failures == threshold`.

### `bucket_new(capacity: int, rate_per_sec: int, now_ms: int) -> TokenBucket`

Creates a full `TokenBucket` holding `capacity` whole tokens (`1..=1000000`) refilling at
`rate_per_sec` tokens per second (`1..=1000000`) anchored at `now_ms`.

- Returns `result.tokens_milli == result.cap_milli`

### `bucket_available(tb: TokenBucket) -> int`

Returns the number of whole tokens currently available in `tb`.

- Returns `result >= 0`

### `bucket_allow(tb: TokenBucket, cost: int, now_ms: int) -> bool`

Refills tokens accrued since `tb.last_ms` (capped at `capacity`), advances `tb.last_ms`
monotonically, and consumes `cost` whole tokens (`1..=1000000`) returning `true` iff available.

### `breaker_call(cb: CircuitBreaker, now_ms: int, op: GuardedOp) -> int`

Evaluates `breaker_allow(cb, now_ms)`; if rejected returns `ERR_REJECTED` (`-2`) without calling
`op`. Otherwise invokes `op()`, automatically recording `breaker_on_success` when `result >= 0` or
`breaker_on_failure(cb, now_ms)` when `result < 0`, and returns `op`'s result code.

### `bucket_call(tb: TokenBucket, cost: int, now_ms: int, op: GuardedOp) -> int`

Evaluates `bucket_allow(tb, cost, now_ms)`; if rate-limited returns `ERR_REJECTED` (`-2`) without
calling `op`, otherwise invokes and returns `op()`.
