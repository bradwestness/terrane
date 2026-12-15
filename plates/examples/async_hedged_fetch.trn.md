# examples/async_hedged_fetch

Structured WASI 0.3 `async` showcase (`(eff async)` + `scope` + `join` + `race` + `async.sleep_ms`
+ `async.yield`). Demonstrates timeout cancellation, parallel fan-out (`max(dt)` virtual clock),
and nested hedged tail-latency requests (`min(dt)` winner with deterministic loser cancellation)
— all proved by Z3 and chaos-tested across 50 deterministic seeds with zero heap allocations.

## Permissions
- Only: `async, clock, io, rng`

## Constants
- `TIMEOUT_CODE = -1`
- `PRIMARY_ID = 101`
- `BACKUP_ID = 202`
- `MAX_LATENCY_MS = 500`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## Functions

### `fetch_with_timeout(latency_ms: int, timeout_ms: int, payload: int) -> int`

Races a simulated network fetch against a timeout deadline, returning `payload` on success or `TIMEOUT_CODE` (`-1`) if the deadline expires first.

- Param `latency_ms`: Simulated backend latency in virtual milliseconds.
- Param `timeout_ms`: Caller timeout budget in virtual milliseconds.
- Param `payload`: Non-negative response payload returned when the fetch wins the race.

#### Contracts
- Given `0 <= latency_ms <= MAX_LATENCY_MS`
- Given `0 <= timeout_ms <= MAX_LATENCY_MS`
- Given `payload >= 0`
- Returns `result == payload || result == TIMEOUT_CODE`

#### Examples
| latency_ms | timeout_ms | payload | returns |
| --- | --- | --- | --- |
| 20 | 100 | 42 | 42 |
| 150 | 50 | 42 | -1 |
| 0 | 10 | 7 | 7 |
| 10 | 0 | 7 | -1 |

### `parallel_fanout(a_ms: int, b_ms: int, a_val: int, b_val: int) -> int`

Runs two simulated RPCs concurrently with structured `join` (advancing virtual time by `max(a_ms, b_ms)`) and returns the sum of both responses.

- Param `a_ms`: Latency of branch A in virtual milliseconds.
- Param `b_ms`: Latency of branch B in virtual milliseconds.
- Param `a_val`: Response value produced by branch A.
- Param `b_val`: Response value produced by branch B.

#### Contracts
- Given `0 <= a_ms <= MAX_LATENCY_MS`
- Given `0 <= b_ms <= MAX_LATENCY_MS`
- Given `0 <= a_val <= 10000`
- Given `0 <= b_val <= 10000`
- Returns `result == a_val + b_val`

#### Examples
| a_ms | b_ms | a_val | b_val | returns |
| --- | --- | --- | --- | --- |
| 30 | 80 | 10 | 32 | 42 |
| 90 | 10 | 100 | 23 | 123 |
| 0 | 0 | 0 | 5 | 5 |

### `hedged_request(base_ms: int, jitter_ms: int, hedge_delay_ms: int, timeout_ms: int) -> int`

Issues a primary request and, after `hedge_delay_ms`, fires a staggered backup replica inside a nested `race` bounded by `timeout_ms`, deterministically cancelling losers.

- Param `base_ms`: Minimum replica response latency in virtual milliseconds.
- Param `jitter_ms`: Upper bound on deterministic RNG latency jitter per replica.
- Param `hedge_delay_ms`: Delay before launching the backup replica.
- Param `timeout_ms`: Overall request deadline in virtual milliseconds.

#### Contracts
- Given `0 <= base_ms <= 200`
- Given `0 <= jitter_ms <= 200`
- Given `0 <= hedge_delay_ms <= 100`
- Given `1 <= timeout_ms <= MAX_LATENCY_MS`
- Returns `result == PRIMARY_ID || result == BACKUP_ID || result == TIMEOUT_CODE`

#### Simulate (50 seeds, seed_start: 500)
- `hedged_request(20, 40, 15, 250)` >= `PRIMARY_ID`
- `hedged_request(100, 100, 50, 10)` == `TIMEOUT_CODE`
- `hedged_request(30, 80, 20, 90)` >= `TIMEOUT_CODE`

#### Sequence: hedged fetch and fanout
- Seed: `500`
```mermaid
sequenceDiagram
    participant Client
    participant Fetcher
    Client->>Fetcher: fetch_with_timeout(20, 100, 42)
    Fetcher-->>Client: 42
    Client->>Fetcher: fetch_with_timeout(150, 50, 42)
    Fetcher-->>Client: -1
    Client->>Fetcher: parallel_fanout(30, 80, 10, 32)
    Fetcher-->>Client: 42
    Client->>Fetcher: hedged_request(100, 100, 50, 10)
    Fetcher-->>Client: -1
```
