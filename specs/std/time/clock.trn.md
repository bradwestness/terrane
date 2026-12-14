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

## `now_ms() -> int`

### Examples
| returns |
| --- |
| DEFAULT_NOW_MS |

## `elapsed_ms(start_ms: int) -> int`
- Returns `result >= 0`

### Examples
| start_ms | returns |
| --- | --- |
| 950 | 50 |
| DEFAULT_NOW_MS | 0 |
| 1200 | 0 |

## `deadline_reached(start_ms: int, timeout_ms: int) -> bool`
- Given `timeout_ms >= 0`

### Examples
| start_ms | timeout_ms | returns |
| --- | --- | --- |
| 950 | 50 | true |
| 950 | 51 | false |
| DEFAULT_NOW_MS | 0 | true |
