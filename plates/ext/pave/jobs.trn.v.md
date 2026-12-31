# ext/pave/jobs

Lightweight, deterministic, bounded in-process background job queue with retries, clamped
exponential backoff, periodic scheduling, and dead-letter recovery (`Only: alloc`, zero external
broker, 100% compatible with `std/sim` deterministic testing).

## Constants
- `JOB_PENDING = 0`
- `JOB_RUNNING = 1`
- `JOB_DONE = 2`
- `JOB_DEAD = 3`
- `JOBS_MAX_CAP = 256`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Invariants
- `JobQueue`: `cap >= 1 and cap <= 256 and count >= 0 and count <= cap and next_id >= 1 and len(ids) == cap and len(states) == cap and len(run_at) == cap and len(intervals) == cap and len(attempts) == cap and len(max_attempts) == cap and len(k_off) == cap and len(k_len) == cap and len(p_off) == cap and len(p_len) == cap and len(e_off) == cap and len(e_len) == cap`

## Behavior

### `jobs_new(cap: int) -> JobQueue`

Allocates a bounded `JobQueue` with capacity clamped to `[1, 256]`.

- Returns `result.count == 0 and result.next_id == 1 and result.cap >= 1 and result.cap <= 256`

### `jobs_enqueue(q: JobQueue, kind: bytes, payload: bytes, run_at_ms: int, max_attempts: int) -> int`

Enqueues a one-shot job scheduled for `run_at_ms` with `max_attempts` clamped to `[1, 16]`.
Returns the monotonic positive `job_id`, or `-1` if `q` is full or `kind` is empty.

- Given `len(kind) <= 128 and len(payload) <= 8192 and run_at_ms >= 0 and run_at_ms <= 4000000000000`
- Returns `result == -1 or result >= 1`

### `jobs_enqueue_periodic(q: JobQueue, kind: bytes, payload: bytes, first_run_ms: int, interval_ms: int, max_attempts: int) -> int`

Enqueues a recurring job that automatically reschedules itself for `now_ms + interval_ms` upon
`jobs_complete`. Returns the monotonic positive `job_id`, or `-1` if full, `kind` is empty, or
`interval_ms < 1`.

- Given `len(kind) <= 128 and len(payload) <= 8192 and first_run_ms >= 0 and first_run_ms <= 4000000000000 and interval_ms <= 86400000`
- Returns `result == -1 or result >= 1`

### `jobs_claim_due(q: JobQueue, now_ms: int) -> ClaimedJob`

Claims the earliest pending job with `run_at_ms <= now_ms`, transitioning it to `JOB_RUNNING` and
incrementing its attempt counter. Returns `ClaimedJob { ok: false, ... }` when no job is due.

- Given `now_ms >= 0 and now_ms <= 4000000000000`
- Unchecked: `selects earliest due slot and extracts kind/payload slices`

### `jobs_complete(q: JobQueue, job_id: int, now_ms: int) -> bool`

Marks running job `job_id` as `JOB_DONE` (or reschedules it to `JOB_PENDING` at
`now_ms + interval_ms` with `attempts = 0` when periodic). Returns `false` if not found or not
currently `JOB_RUNNING`.

- Given `now_ms >= 0 and now_ms <= 4000000000000`
- Unchecked: `transitions matching running job slot to done or next periodic schedule`

### `jobs_fail(q: JobQueue, job_id: int, err_msg: bytes, now_ms: int, base_backoff_ms: int) -> bool`

Records a failure for running job `job_id`. If `attempts < max_attempts`, reschedules it to
`JOB_PENDING` with clamped exponential backoff (`base_backoff_ms * 2^(attempt-1)`, capped at 1 hour);
otherwise transitions it to `JOB_DEAD`.

- Given `len(err_msg) <= 512 and now_ms >= 0 and now_ms <= 4000000000000 and base_backoff_ms >= 0 and base_backoff_ms <= 3600000`
- Unchecked: `records error message and reschedules with exponential backoff or dead-letters slot`

### `jobs_requeue_dead(q: JobQueue, job_id: int, now_ms: int) -> bool`

Moves dead-lettered job `job_id` (`JOB_DEAD`) back to `JOB_PENDING` scheduled at `now_ms` with
`attempts = 0`.

- Given `now_ms >= 0 and now_ms <= 4000000000000`
- Unchecked: `resets dead-lettered slot to pending at now_ms`

### `jobs_stats(q: JobQueue) -> JobStats`

Returns exact counts of `pending`, `running`, `done`, and `dead` jobs currently in `q`.

- Returns `result.pending >= 0 and result.running >= 0 and result.done >= 0 and result.dead >= 0`
