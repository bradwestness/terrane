# examples/order_fsm

Order lifecycle state machine combining zero-allocation unit enums (`OrderState`, `OrderEvent`), a payload-carrying tagged union (`TransitionResult`), exhaustive `match`, and Z3-proved monotonic state-machine invariants.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 4 KB
- Fuel: <= 10,000

## `is_terminal(state: OrderState) -> bool`
- Returns: `result == (tag(state) >= 3)`

## `step_order(state: OrderState, event: OrderEvent) -> TransitionResult`
- Returns: `tag(state) >= 3 => is(result, Rejected)`

## `apply_event_code(state: OrderState, event: OrderEvent) -> int`
- Returns: `tag(state) >= 3 => result < 0`

### Examples
| state | event | returns |
|---|---|---|
| 0 | 0 | 1 |
| 1 | 1 | 2 |
| 2 | 2 | 3 |
| 0 | 3 | 4 |
| 2 | 4 | 5 |
| 0 | 2 | -2 |
| 3 | 3 | -1 |
| 4 | 0 | -1 |
