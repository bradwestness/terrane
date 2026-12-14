# std/time/clock

Virtualized deterministic monotonic clock and deadline checks.

## Permissions
- Only: `clock`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 1,000

## `now_ms() -> int`

## `elapsed_ms(start_ms: int) -> int`
- Returns `result >= 0`

## `deadline_reached(start_ms: int, timeout_ms: int) -> bool`
- Given `timeout_ms >= 0`
