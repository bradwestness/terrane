# std/io/sys

Native runtime process telemetry (`read_mem_stats` via `sys.mem_stats`) and symbolicated crash
diagnostics (`panic`, `assert_or_panic` via `sys.panic`).

## Permissions
- Only: `alloc, io`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 64 KB
- Fuel: <= 10,000
- Overflow: checked

## Behavior

### `read_mem_stats() -> MemStats`

Queries live process memory and descriptor telemetry via `(host sys.mem_stats out)`:
`arena_used_bytes`, `arena_cap_bytes`, `heap_live_bytes`, `heap_alloc_count`, `peak_rss_bytes`,
and `open_fds`.

### `panic(msg: bytes) -> unit`

Emits a human-readable panic report with a `.rodata`-symbolicated native stack backtrace to
`stderr` and terminates with exit code `101` (traps with `unreachable` in Wasm).

### `assert_or_panic(cond: bool, msg: bytes) -> unit`

Returns immediately when `cond` is `true`; otherwise invokes `panic(msg)`.
