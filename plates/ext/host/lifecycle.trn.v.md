# ext/host/lifecycle

Z3-verified monotonic application lifecycle state machine (`INIT -> STARTING -> STARTED -> STOPPING -> STOPPED`),
in-flight request tracking, graceful shutdown drain deadlines, and built-in `/healthz` & `/readyz`
JSON HTTP probe responses (`Only: alloc`).

## Constants
- `PHASE_INIT = 0`
- `PHASE_STARTING = 1`
- `PHASE_STARTED = 2`
- `PHASE_STOPPING = 3`
- `PHASE_STOPPED = 4`

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` monotonic service lifecycle state machine (`INIT -> STARTING -> STARTED -> STOPPING -> STOPPED`) with built-in `/healthz` (`healthz_response`) and `/readyz` (`readyz_response`).

## Behavior

### `host_state_new(service_name: bytes, drain_timeout_ms: int) -> HostState`

Creates a new `HostState` in `PHASE_INIT` (`0`) with `drain_timeout_ms` clamped to `0..=600000`.

### `host_phase_name(phase: int) -> bytes`

Maps a lifecycle phase constant (`0..=4`) to its canonical lowercase name (`"init"`, `"starting"`,
`"started"`, `"stopping"`, `"stopped"`).

| phase | returns |
| --- | --- |
| 0 | "init" |
| 1 | "starting" |
| 2 | "started" |
| 3 | "stopping" |
| 4 | "stopped" |

### `host_begin_start(h: HostState) -> bool`

Transitions `h` from `PHASE_INIT` to `PHASE_STARTING`. Returns `false` if already started or failed.

### `host_service_started(h: HostState) -> unit`

Records that one managed singleton service completed startup during `PHASE_STARTING`.

### `host_mark_started(h: HostState) -> bool`

Transitions `h` from `PHASE_STARTING` to `PHASE_STARTED` when not failed, enabling traffic acceptance
and `/readyz` `200 OK`.

### `host_mark_failed(h: HostState) -> unit`

Marks `h` as unhealthy (`failed = true`), immediately failing both `/healthz` and `/readyz` probes.

### `host_begin_stop(h: HostState, now_ms: int) -> bool`

Transitions `h` from `PHASE_STARTING` or `PHASE_STARTED` to `PHASE_STOPPING` at timestamp `now_ms`,
immediately flipping `/readyz` to `503 Service Unavailable` and stopping new request admission while
in-flight requests drain.

### `host_service_stopped(h: HostState) -> unit`

Decrements the started-services counter during reverse-order teardown in `PHASE_STOPPING`.

### `host_mark_stopped(h: HostState) -> bool`

Transitions `h` from `PHASE_STOPPING` to terminal `PHASE_STOPPED`.

### `host_is_live(h: HostState) -> bool`

Returns `true` while the host is alive (`phase != PHASE_STOPPED` and not `failed`).

### `host_is_ready(h: HostState) -> bool`

Returns `true` iff `phase == PHASE_STARTED` and not `failed`.

### `host_should_accept(h: HostState) -> bool`

Returns `true` iff new requests may be admitted (`phase == PHASE_STARTED` and not `failed`).

### `host_enter_request(h: HostState) -> bool`

Admits a new request when `host_should_accept(h)` is `true`, incrementing `in_flight` and
`total_requests`.

### `host_leave_request(h: HostState) -> unit`

Decrements `in_flight` (clamped at `0`) when a request completes.

### `host_drain_done(h: HostState, now_ms: int) -> bool`

Returns `true` in `PHASE_STOPPING` once `in_flight == 0` or `now_ms - stop_started_ms >= drain_timeout_ms`.

### `healthz_response(h: HostState) -> bytes`

Returns a `200 OK` JSON envelope (`{"status":"ok","service":"...","phase":"..."}`) when live, or
`503 Service Unavailable` when failed or stopped.

- Returns `len(result) >= 8`

### `readyz_response(h: HostState) -> bytes`

Returns a `200 OK` JSON envelope (`{"status":"ready","service":"...","in_flight":N}`) when
`PHASE_STARTED`, or `503 Service Unavailable` (`{"status":"not_ready",...}`) during `init`,
`starting`, `stopping`, `stopped`, or failed states.

- Returns `len(result) >= 8`
