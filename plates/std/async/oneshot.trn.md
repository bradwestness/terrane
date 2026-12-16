# std/async/oneshot

Single-use request/reply channel (`Oneshot`) with Z3-proved one-shot state machine
(`0 = Pending`, `1 = Sent`, `2 = Received`, `3 = Closed`) ensuring at-most-once delivery
and cooperative `async.sleep_ms` waiting.

## Invariants
- `Oneshot`: `0 <= state <= 3`

## Behavior

### `oneshot_new() -> Oneshot`

Creates a fresh `Oneshot` channel in `Pending` (`state == 0`) state.

- Returns `result.state == 0`

### `oneshot_send(o: Oneshot, val_in: int) -> bool`

Delivers `val_in` into `o` iff `o.state == 0` (`Pending`), transitioning to `Sent` (`1`) and returning `true`; returns `false` if already sent, received, or closed.

### `oneshot_close(o: Oneshot) -> bool`

Cancels a pending `Oneshot` (`0 -> 3`), returning `true` iff it transitioned from `Pending`.

### `oneshot_is_ready(o: Oneshot) -> bool`

Returns `true` iff a value has been sent and not yet consumed (`o.state == 1`).

### `oneshot_is_closed(o: Oneshot) -> bool`

Returns `true` iff `o` was cancelled/closed before delivery (`o.state == 3`).

### `oneshot_try_recv_or(o: Oneshot, default_val: int) -> int`

Consumes the delivered value iff `o.state == 1` (`Sent -> Received`), returning `default_val` otherwise.

### `oneshot_wait_or(o: Oneshot, default_val: int, max_polls: int, wait_ms: int) -> int`

Cooperatively polls up to `max_polls` times with `wait_ms` virtual backoff until `Sent` or `Closed`, consuming and returning the delivered value once or `default_val`.

- Given `1 <= max_polls <= 16 and 0 <= wait_ms <= 10000`

### `oneshot_demo(val_in: int) -> int`

Verifies single-delivery send, rejection of duplicate send, single consumption, and rejection of second receive, returning `val_in` on success.

- Given `-1000000 <= val_in <= 1000000`

| val_in | returns |
| --- | --- |
| 0 | 0 |
| 42 | 42 |
| -7 | -7 |

#### Fuzz (20 runs, `v`: int(-1000..=1000))
- `oneshot_demo(v) == v`
