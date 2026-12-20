# runtime/wasm/interp

Core WebAssembly 1.0 stack-machine interpreter with O(1) pre-indexed structured control flow,
Z3-verified bounds-checked linear memory, deterministic fuel and memory metering, and full
`wasi_snapshot_preview1` + Terrane `env` host import support.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 192 KB
- Fuel: <= 500,000,000
- Overflow: checked

## Behavior

### `trap_message(code: int) -> bytes`

Maps an interpreter trap/error status code to a concise human-readable diagnostic message.

| code | returns |
| --- | --- |
| 0 | "ok" |
| 1 | "wasm trap: unreachable" |
| 2 | "wasm trap: out of bounds memory access" |
| 3 | "wasm trap: integer divide by zero" |
| 4 | "wasm trap: integer overflow" |
| 5 | "wasm trap: out of fuel" |

### `run_wasm_module(wasm: bytes, fn_name: bytes, args_i64: buf, argc: int, cli_args_nul: bytes, fuel_limit: int, mem_limit_pages: int, seed: int, out_metrics: buf) -> bytes`

Decodes, instantiates, and executes `wasm` without a preopened WASI filesystem root.

- Given `len(out_metrics) >= 6 and 0 <= argc <= len(args_i64)`

### `run_wasm_module_fs(wasm: bytes, fn_name: bytes, args_i64: buf, argc: int, cli_args_nul: bytes, fs_root: bytes, fs_ro: bool, fuel_limit: int, mem_limit_pages: int, seed: int, out_metrics: buf) -> bytes`

Decodes, instantiates, and executes `wasm`, invoking export `fn_name` (or `"_start"` / `"main"`
when `fn_name` is empty) with `args_i64[0..argc]`, CLI args `cli_args_nul`, optional sandboxed WASI
preopen `fs_root` (read-only when `fs_ro` is `true`), deterministic fuel cap `fuel_limit`, linear
memory cap `mem_limit_pages`, and PRNG `seed`.

Writes `[status_code, ret_val, fuel_used, mem_pages, exit_code, has_ret]` into `out_metrics[0..6]`.
Returns empty bytes on success or clean WASI `proc_exit`, or a diagnostic message on decode/runtime trap.

- Given `len(out_metrics) >= 6 and 0 <= argc <= len(args_i64)`

### `run_wasm_module_comp(wasm: bytes, prov_pack: bytes, fn_name: bytes, args_i64: buf, argc: int, cli_args_nul: bytes, fs_root: bytes, fs_ro: bool, fuel_limit: int, mem_limit_pages: int, seed: int, out_metrics: buf) -> bytes`

Executes consumer Core Wasm module `wasm` alongside length-prefixed provider Core Wasm modules packed
in `prov_pack` (`[u32_le len][core_wasm]...`). Non-WASI/non-`env` imports are dispatched across
isolated linear memories to matching provider exports (trying exact and kebab-to-snake names) under
a shared deterministic fuel cap.

- Given `len(out_metrics) >= 6 and 0 <= argc <= len(args_i64)`

### `run_wasm_stdio(wasm: bytes, cli_args_nul: bytes, stdin_data: bytes, fuel_limit: int, mem_limit_pages: int, seed: int, out_metrics: buf) -> bytes`

Executes a WASI Preview 1 `.wasm` module (`_start` or `main`) with `stdin_data` supplied on `fd = 0`
and `fd = 1` stdout captured in memory. Returns `[0][captured_stdout]` on success or clean
`proc_exit(0)`, or `[1][error_message]` on decode/runtime trap or non-zero exit.

- Given `len(out_metrics) >= 6`
- Returns `len(result) >= 1`
