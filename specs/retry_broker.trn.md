# examples/retry_broker

Idempotent at-least-once payment/webhook retry broker verified under multi-seed deterministic
chaos simulation (`std/sim/world` + `std/alloc/map`). Proves **never double-charge**, **monotonic
virtual time**, and **retry convergence** across drops, duplicate storms, latency jitter, and
downstream 503 failures—with zero bytecode rewriting and 1-seed replay.

## Permissions
- Only: `alloc, rng`

## Dependencies
- `std` (allow: `alloc, rng`)

## Topology
```mermaid
flowchart LR
    retry_broker -->|alloc, rng| std
```

## Constants
- `MAX_JOBS = 24`
- `ERR_DOUBLE_CHARGE = -1`
- `ERR_CLOCK_REGRESSED = -2`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 256 KB
- Fuel: <= 150,000

## `run_retry_broker(jobs: int, drop_pct: int, dup_pct: int, fail503_pct: int) -> int`
- Given `0 <= jobs <= MAX_JOBS`
- Given `0 <= drop_pct <= 50`
- Given `0 <= dup_pct <= 60`
- Given `0 <= fail503_pct <= 40`
- Returns `ERR_CLOCK_REGRESSED <= result <= jobs`

### Examples
| jobs | drop_pct | dup_pct | fail503_pct | seed | returns |
| --- | --- | --- | --- | --- | --- |
| 0 | 25 | 40 | 20 | 1 | 0 |
| 8 | 0 | 0 | 0 | 1 | 8 |
| 8 | 0 | 60 | 0 | 42 | 8 |

### Simulate (50 seeds, seed_start: 1000)
- `run_retry_broker(10, 0, 0, 0)` == `10`
- `run_retry_broker(10, 0, 60, 0)` == `10`
- `run_retry_broker(8, 25, 40, 20)` == `8`
- `run_retry_broker(8, 50, 50, 40)` >= `0`

### Sequence: deterministic chaos convergence
- Seed: `1000`
```mermaid
sequenceDiagram
    participant Test
    participant Broker
    Test->>Broker: run_retry_broker(8, 0, 0, 0)
    Broker-->>Test: 8
    Test->>Broker: run_retry_broker(8, 25, 40, 20)
    Broker-->>Test: 8
    Test->>Broker: run_retry_broker(8, 0, 60, 0)
    Broker-->>Test: 8
```
