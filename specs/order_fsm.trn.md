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

### Examples
| state | returns |
| --- | --- |
| Pending | false |
| Authorized | false |
| Captured | false |
| Shipped | true |
| Cancelled | true |
| Refunded | true |

## `step_order(state: OrderState, event: OrderEvent) -> TransitionResult`
- Returns: `tag(state) >= 3 => is(result, Rejected)`

### State Machine
- Terminal check: `is_terminal`

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Authorized : Authorize
    Pending --> Cancelled : Cancel
    Authorized --> Captured : Capture
    Authorized --> Cancelled : Cancel
    Captured --> Shipped : Ship
    Captured --> Refunded : Refund
    Shipped --> [*]
    Cancelled --> [*]
    Refunded --> [*]
```

### Examples
| state | event | returns |
| --- | --- | --- |
| Pending | Authorize | Applied(Authorized) |
| Authorized | Capture | Applied(Captured) |
| Captured | Ship | Applied(Shipped) |
| Pending | Cancel | Applied(Cancelled) |
| Captured | Refund | Applied(Refunded) |
| Pending | Ship | Rejected(2) |
| Shipped | Cancel | Rejected(1) |
| Cancelled | Authorize | Rejected(1) |

## `apply_event_code(state: OrderState, event: OrderEvent) -> int`
- Returns: `tag(state) >= 3 => result < 0`

### State Machine
```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Authorized : Authorize
    Pending --> Cancelled : Cancel
    Authorized --> Captured : Capture
    Authorized --> Cancelled : Cancel
    Captured --> Shipped : Ship
    Captured --> Refunded : Refund
    Shipped --> [*]
    Cancelled --> [*]
    Refunded --> [*]
```

### Examples
| state | event | returns |
| --- | --- | --- |
| Pending | Authorize | 1 |
| Authorized | Capture | 2 |
| Captured | Ship | 3 |
| Pending | Cancel | 4 |
| Captured | Refund | 5 |
| Pending | Ship | -2 |
| Shipped | Cancel | -1 |
| Cancelled | Authorize | -1 |

## Sequence: end-to-end order fulfillment trace
```mermaid
sequenceDiagram
    participant Client
    participant OrderFSM
    Client->>OrderFSM: step_order(Pending, Authorize)
    OrderFSM-->>Client: Applied(Authorized)
    Client->>OrderFSM: step_order(Authorized, Capture)
    OrderFSM-->>Client: Applied(Captured)
    Client->>OrderFSM: step_order(Captured, Ship)
    OrderFSM-->>Client: Applied(Shipped)
    Client->>OrderFSM: is_terminal(Shipped)
    OrderFSM-->>Client: true
    Client->>OrderFSM: apply_event_code(Shipped, Cancel)
    OrderFSM-->>Client: -1
```
