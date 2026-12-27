# ext/jobs/core

Pure (`Only: alloc`) Z3-verified core types, lifecycle state machine, overflow-proof exponential
backoff with deterministic jitter, identifier validators, and JSON serializers for Terrane's
durable background job queues and transactional outbox (`plates/ext/jobs`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Constants
- `JOB_PENDING = 0`
- `JOB_RUNNING = 1`
- `JOB_COMPLETED = 2`
- `JOB_DEAD_LETTER = 3`
- `JOB_CANCELLED = 4`
- `OUTBOX_PENDING = 0`
- `OUTBOX_PUBLISHED = 1`
- `OUTBOX_DEAD_LETTER = 2`
- `OUTCOME_OK = 0`
- `OUTCOME_RETRY = 1`
- `OUTCOME_FATAL = 2`
- `MAX_BACKOFF_MS = 86400000`
- `MAX_LEASE_MS = 3600000`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `RetryPolicy`: `1 <= max_attempts <= 100 and 0 <= base_delay_ms <= max_delay_ms and max_delay_ms <= 86400000 and 0 <= jitter_pct <= 100 and 1000 <= lease_ms <= 3600000`

## Guidance
- Use `retry_policy_default()` (5 attempts, 1 s base, 5 min cap, 25% jitter, 30 s lease) or `retry_policy_new(...)` to construct Z3-bounded retry policies, and return `job_outcome_ok()`, `job_outcome_retry(err)`, or `job_outcome_fatal(err)` from worker handlers.

## Behavior

### `job_is_terminal(state: JobState) -> bool`

Returns `true` iff `state` is a terminal job state (`Completed` or `Cancelled`).

| state | returns |
| --- | --- |
| Pending | false |
| Running | false |
| Completed | true |
| DeadLetter | false |
| Cancelled | true |

### `job_step_fsm(state: JobState, event: JobEvent) -> JobTransition`

Deterministic job lifecycle transition function exhaustively verified against the Mermaid
state diagram (`Completed` and `Cancelled` are strictly terminal; `DeadLetter` may only be
replayed via `Requeue`).

- When `state is Completed or state is Cancelled`, returns `result is Rejected`

#### State Machine
- Terminal check: `job_is_terminal`

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Running : Claim
    Pending --> Cancelled : Cancel
    Running --> Completed : Succeed
    Running --> Pending : RetrySchedule
    Running --> DeadLetter : DeadLettered
    DeadLetter --> Pending : Requeue
    Completed --> [*]
    Cancelled --> [*]
```

### `job_next_status_on_failure(attempt: int, max_attempts: int, fatal: bool) -> int`

Determines the next numeric job status after a failed execution attempt or expired lease:
returns `JOB_DEAD_LETTER` (`3`) when `fatal` is `true` or `attempt >= max_attempts`, otherwise
`JOB_PENDING` (`0`) for retry scheduling.

- Given `attempt >= 0 and max_attempts >= 1`
- Returns `result == 0 or result == 3`
- When `fatal or attempt >= max_attempts`, returns `result == 3`
- When `not fatal and attempt < max_attempts`, returns `result == 0`

| attempt | max_attempts | fatal | returns |
| --- | --- | --- | --- |
| 1 | 5 | false | 0 |
| 5 | 5 | false | 3 |
| 1 | 5 | true | 3 |

### `retry_policy_default() -> RetryPolicy`

Returns the default production retry policy (`max_attempts = 5`, `base_delay_ms = 1000`,
`max_delay_ms = 300000`, `jitter_pct = 25`, `lease_ms = 30000`).

- Returns `result.max_attempts == 5 and result.base_delay_ms == 1000 and result.max_delay_ms == 300000 and result.jitter_pct == 25 and result.lease_ms == 30000`

### `retry_policy_new(max_attempts: int, base_delay_ms: int, max_delay_ms: int, jitter_pct: int, lease_ms: int) -> RetryPolicy`

Constructs a `RetryPolicy` clamping every field to safe non-overflowing bounds.

- Returns `1 <= result.max_attempts <= 100 and 0 <= result.base_delay_ms <= result.max_delay_ms and result.max_delay_ms <= 86400000 and 0 <= result.jitter_pct <= 100 and 1000 <= result.lease_ms <= 3600000`

### `compute_backoff_ms(policy: RetryPolicy, attempt: int, seed: int) -> int`

Computes overflow-proof capped exponential backoff (`base_delay_ms * 2^(min(max(attempt - 1, 0), 20))`
clamped to `max_delay_ms`) with deterministic symmetric jitter bounded by `jitter_pct`, always
remaining within `0 <= result <= policy.max_delay_ms`.

- Given `attempt >= 0`
- Returns `0 <= result <= policy.max_delay_ms`

#### Fuzz (30 runs, `attempt`: int(1..=10), `seed`: int(0..=1000000))
- `0 < compute_backoff_ms(retry_policy_default(), attempt, seed) <= 300000`
- `compute_backoff_ms(retry_policy_new(5, 1000, 300000, 0, 30000), 3, seed) == 4000`

### `compute_next_run_at(policy: RetryPolicy, attempt: int, now_ms: int, seed: int) -> int`

Computes the next eligible execution timestamp (`now_ms + compute_backoff_ms(...)`), clamped to
avoid signed 64-bit overflow and always `>= now_ms`.

- Given `attempt >= 0 and 0 <= now_ms <= 4611686018427387903`
- Returns `result >= now_ms and result <= now_ms + policy.max_delay_ms`

#### Fuzz (10 runs, `now_ms`: int(1000..=5000000))
- `compute_next_run_at(retry_policy_new(5, 1000, 300000, 0, 30000), 2, now_ms, 0) == now_ms + 2000`

### `valid_queue_name(name: bytes) -> bool`

Returns `true` iff `name` is `1..=64` ASCII characters in `[A-Za-z0-9._-]`.

| name | returns |
| --- | --- |
| "default" | true |
| "emails.high-priority_1" | true |
| "" | false |
| "bad;drop" | false |

### `valid_job_kind(kind: bytes) -> bool`

Returns `true` iff `kind` is `1..=128` ASCII characters in `[A-Za-z0-9._:/-]`.

| kind | returns |
| --- | --- |
| "email:send" | true |
| "weir/orders.dispatch" | true |
| "" | false |
| "bad kind" | false |

### `valid_idempotency_key(key: bytes) -> bool`

Returns `true` iff `key` is `0..=128` printable ASCII bytes (`0x20..=0x7E`).

| key | returns |
| --- | --- |
| "" | true |
| "order-123:receipt" | true |
| "bad\nkey" | false |

### `job_record_empty() -> JobRecord`

Constructs an empty sentinel `JobRecord` (`id == 0`) representing "no job claimed".

- Returns `result.id == 0`

### `outbox_record_empty() -> OutboxRecord`

Constructs an empty sentinel `OutboxRecord` (`id == 0`) representing "no due outbox event".

- Returns `result.id == 0`

### `job_outcome_ok() -> JobOutcome`

Returns a successful `JobOutcome` (`OUTCOME_OK = 0`).

- Returns `result.kind == 0`

### `job_outcome_retry(error_msg: bytes) -> JobOutcome`

Returns a retryable failure `JobOutcome` (`OUTCOME_RETRY = 1`) carrying `error_msg`.

- Returns `result.kind == 1`

### `job_outcome_fatal(error_msg: bytes) -> JobOutcome`

Returns a non-retryable fatal `JobOutcome` (`OUTCOME_FATAL = 2`) routing directly to Dead-Letter.

- Returns `result.kind == 2`

### `job_stats_json(stats: JobStats) -> bytes`

Serializes queue depth counts into RFC 8259 JSON (`pending`, `running`, `completed`, `dead_letter`, `cancelled`, `total`).

- Returns `len(result) >= 2`

### `job_record_json(job: JobRecord) -> bytes`

Serializes a `JobRecord` into RFC 8259 JSON for admin dashboards, DLQ inspection, and logging.

- Returns `len(result) >= 2`

### `outbox_record_json(ev: OutboxRecord) -> bytes`

Serializes an `OutboxRecord` into RFC 8259 JSON for outbox diagnostics and Weir/Kafka inspection.

- Returns `len(result) >= 2`
