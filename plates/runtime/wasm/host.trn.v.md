# runtime/wasm/host

Host import dispatcher for the pure-Terrane Wasm runtime, bridging both `wasi_snapshot_preview1`
(`fd_write`, `fd_read`, `args_sizes_get`, `args_get`, `environ_sizes_get`, `environ_get`,
`clock_time_get`, `fd_fdstat_get`, `fd_prestat_get`, `fd_close`, `fd_seek`, `random_get`,
`proc_exit`) and Terrane `env` host imports (`io.*`, `fs.*`, `clock.now`, `rng.next_i64`).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 32 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `host_ctx_new(cli_args_nul: bytes, seed: int) -> HostCtx`

Creates a deterministic host context holding NUL-delimited CLI arguments, PRNG state seeded from
`seed`, monotonic virtual clock counter, and WASI exit status fields.

### `alloc_terrane_bytes(mem: runtime/wasm/memory::WasmMem, globals: buf, n_globals: int, payload: bytes, ok: buf) -> int`

Allocates `payload` into Wasm linear memory using global 0 (`__terrane_heap_ptr`), growing memory
if needed, and returns the packed Terrane `bytes` handle `(ptr << 32) | len`.

- Given `len(ok) >= 1 and 0 <= n_globals <= len(globals) and 0 <= mem.pages <= mem.limit_pages and mem.limit_pages <= 512 and len(mem.data) == mem.pages * 65536`

### `dispatch_host_import(wasm: bytes, meta: buf, args: buf, mem: runtime/wasm/memory::WasmMem, globals: buf, hctx: HostCtx, out_res: buf) -> int`

Dispatches a single imported function call described by `meta = [mod_off, mod_len, fn_off, fn_len, n_args, n_globals]`
against `mem`, `globals`, and `hctx`. Stores the optional scalar return value in `out_res[0]` and
returns `0` on success, `1` on clean `proc_exit`, `11` on unknown import, or `12` on host/memory trap.

- Given `len(meta) >= 6 and len(args) >= 8 and len(out_res) >= 2 and 0 <= mem.pages <= mem.limit_pages and mem.limit_pages <= 512 and len(mem.data) == mem.pages * 65536`
