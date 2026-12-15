# std/time/clock

Virtualized deterministic monotonic clock and deadline checks.

## Permissions
- Only: `clock`

## Constants
- `DEFAULT_NOW_MS = 1000`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 1,000
- Overflow: checked

## Functions

### `now_ms() -> int`

Reads the current virtual monotonic timestamp in milliseconds from the host `clock` capability.

#### Examples
| returns |
| --- |
| DEFAULT_NOW_MS |

### `elapsed_ms(start_ms: int) -> int`

Returns saturating milliseconds elapsed since `start_ms` (`0` if `start_ms` is in the future).

#### Contracts
- Returns `result >= 0`

#### Examples
| start_ms | returns |
| --- | --- |
| 950 | 50 |
| DEFAULT_NOW_MS | 0 |
| 1200 | 0 |

### `deadline_reached(start_ms: int, timeout_ms: int) -> bool`

Returns `true` if at least `timeout_ms` virtual milliseconds have elapsed since `start_ms`.

#### Contracts
- Given `timeout_ms >= 0`

#### Examples
| start_ms | timeout_ms | returns |
| --- | --- | --- |
| 950 | 50 | true |
| 950 | 51 | false |
| DEFAULT_NOW_MS | 0 | true |
