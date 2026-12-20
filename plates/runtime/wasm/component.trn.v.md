# runtime/wasm/component

WebAssembly Component Model (`\0asm\x0d\x00\x01\x00`) loader and shared-nothing Canonical ABI
runner supporting both standalone Terrane Components (`terrane build --component`) and composed
multi-Component binaries (`terrane plate compose`).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 192 KB
- Fuel: <= 500,000,000
- Overflow: checked

## Behavior

### `has_component_magic(src: bytes) -> bool`

Returns `true` iff `src` begins with the 8-byte WebAssembly Component Model header
`\0asm\x0d\x00\x01\x00`.

| src | returns |
| --- | --- |
| b"\x00asm\x0d\x00\x01\x00" | true |
| b"\x00asm\x01\x00\x00\x00" | false |
| b"\x00asm" | false |
| "" | false |

### `kebab_to_snake(name: bytes) -> bytes`

Converts a WIT kebab-case export identifier (e.g. `"clamp-add"`) into its canonical core Wasm
snake_case name (`"clamp_add"`).

| name | returns |
| --- | --- |
| "clamp-add" | "clamp_add" |
| "main" | "main" |
| "safe-div-mod" | "safe_div_mod" |
| "" | "" |

### `run_component_module(comp: bytes, fn_name: bytes, args_i64: buf, argc: int, cli_args_nul: bytes, fs_root: bytes, fs_ro: bool, fuel_limit: int, mem_limit_pages: int, seed: int, out_metrics: buf) -> bytes`

Decodes a standalone or composed WebAssembly Component (`comp`), extracts nested provider and
consumer Core Wasm modules with isolated linear memories, resolves WIT kebab-case or core
snake_case export names, and executes `fn_name` (defaulting to `"_start"` / `"main"`).

Writes `[status_code, ret_val, fuel_used, mem_pages, exit_code, has_ret]` into `out_metrics[0..6]`.

- Given `len(out_metrics) >= 6 and 0 <= argc <= len(args_i64)`
