# std/async/semaphore

Cooperative async counting `Semaphore` with Z3-proved permit conservation (`0 <= available <= max_permits`),
explicit closure, and deterministic `async.sleep_ms` acquisition backoff.

## Invariants
- `Semaphore`: `1 <= max_permits <= 65536 and 0 <= available <= max_permits`

## Behavior

### `sem_new(permits: int) -> Semaphore`

Creates an open `Semaphore` initialized with `permits` available permits (`1..=65536`).

- Given `1 <= permits <= 65536`
- Returns `result.available == permits and result.max_permits == permits and result.closed == false`

### `sem_available(s: Semaphore) -> int`

Returns the number of currently available permits.

- Returns `0 <= result <= s.max_permits`

### `sem_close(s: Semaphore) -> unit`

Closes `s` so subsequent acquire attempts return `false`.

- Returns `s.closed == true`

### `sem_try_acquire(s: Semaphore, count: int) -> bool`

Atomically acquires `count` permits (`1..=65536`) iff `s` is open and `s.available >= count`.

- Given `1 <= count <= 65536`

### `sem_acquire_with_backoff(s: Semaphore, count: int, max_retries: int, wait_ms: int) -> bool`

Attempts to acquire `count` permits, retrying up to `max_retries` times with `wait_ms` virtual sleep backoff while open.

- Given `1 <= count <= 65536 and 1 <= max_retries <= 16 and 0 <= wait_ms <= 10000`

### `sem_release(s: Semaphore, count: int) -> int`

Releases up to `count` permits (`0..=65536`), clamped at `s.max_permits`, and returns the new `available` permit count.

- Given `0 <= count <= 65536`
- Returns `0 <= result <= s.max_permits`

### `sem_demo(max_p: int, req_a: int, req_b: int) -> int`

Acquires `req_a` permits, attempts to acquire `req_b` permits, releases `req_a`, and returns the resulting available permit count (`max_p` if `req_b` was denied, or `max_p - req_b` if both succeeded).

- Given `1 <= max_p <= 64 and 1 <= req_a <= max_p and 1 <= req_b <= max_p`
- Returns `0 <= result <= max_p`

| max_p | req_a | req_b | returns |
| --- | --- | --- | --- |
| 4 | 2 | 2 | 2 |
| 4 | 3 | 2 | 4 |
| 8 | 1 | 5 | 3 |

#### Fuzz (20 runs, `p`: int(2..=32), `a`: int(1..=2))
- `sem_demo(p, a, a) <= p`
