# std/time/clock

Virtualized deterministic monotonic clock and deadline checks.

## Constants
- `DEFAULT_NOW_MS = 1000`

## Limits
- Wasm size: <= 2 KB

## Behavior

### `now_ms() -> int`

Reads the current virtual monotonic timestamp in milliseconds from the host `clock` capability.

| returns |
| --- |
| DEFAULT_NOW_MS |

### `elapsed_ms(start_ms: int) -> int`

Returns saturating milliseconds elapsed since `start_ms` (`0` if `start_ms` is in the future).

- Returns `result >= 0`

| start_ms | returns |
| --- | --- |
| 950 | 50 |
| DEFAULT_NOW_MS | 0 |
| 1200 | 0 |

### `deadline_reached(start_ms: int, timeout_ms: int) -> bool`

Returns `true` if at least `timeout_ms` virtual milliseconds have elapsed since `start_ms`.

- Given `timeout_ms >= 0`

| start_ms | timeout_ms | returns |
| --- | --- | --- |
| 950 | 50 | true |
| 950 | 51 | false |
| DEFAULT_NOW_MS | 0 | true |

### `sleep_ms(ms: int) -> unit`

Suspends execution for `ms` milliseconds via the host `clock` capability (`clock.sleep_ms`). Non-positive values (`ms <= 0`) return immediately.

### `now_ns() -> int`

Reads the current Unix / virtual timestamp in nanoseconds from the host `clock` capability (`clock.now_ns`).

### `elapsed_ns(start_ns: int) -> int`

Returns saturating nanoseconds elapsed since `start_ns` (`0` if `start_ns` is in the future).

- Returns `result >= 0`
