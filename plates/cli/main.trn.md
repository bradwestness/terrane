# cli/main

Executable entrypoint and unified self-hosted ABI for the `terrane` CLI and MCP oracle server,
composing `cli/argv/router`, `cli/mcp/proto`, and `std/io/console`.

## Permissions
- Only: `console`

## Dependencies
- `std` (allow: `alloc, io`)
- `cli/argv` (allow: `alloc`)
- `cli/mcp` (allow: `alloc`)
- `cli/workspace` (allow: `alloc`)

## Limits
- Wasm size: <= 40 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `main(args: text) -> int`

Executable Plate entrypoint for `terrane run cli -- <args...>`: converts space-delimited arguments to NUL-delimited `argv`, routes via `cli/argv/router::parse_argv`, prints help/version/error output via `std/io/console::print`, and returns `0` on success or `2` on usage error.

#### Contracts
- Assumes `len(args) <= 4096`
- Guarantees `0 <= result <= 2`

| args | returns |
| --- | --- |
| "--version" | 0 |
| "--help" | 0 |
| "mcp" | 0 |
| "bogus-cmd" | 2 |

### `parse_argv(argv_nul: bytes, version: bytes) -> bytes`

Parses NUL-delimited CLI arguments into a canonical TLV command plan (`0`), printable help/version text (`1`), or usage error (`2`).

#### Contracts
- Assumes `len(argv_nul) <= 65536 && len(version) <= 64`
- Guarantees `len(result) >= 1`

### `mcp_route_line(line: bytes, version: bytes) -> bytes`

Parses a JSON-RPC 2.0 request line into ignore (`0`), direct JSON-RPC response (`1`), or tool-dispatch TLV (`2`).

#### Contracts
- Assumes `len(line) <= 1048576 && len(version) <= 64`
- Guarantees `len(result) >= 1`

### `mcp_wrap_tool_result(id_raw: bytes, payload_text: bytes, is_error: bool) -> bytes`

Serializes a JSON-RPC 2.0 MCP `tools/call` response envelope.

#### Contracts
- Assumes `len(id_raw) <= 256 && len(payload_text) <= 1048576`
- Guarantees `len(result) >= 16`

### `resolve_spec_module_path(spec_path: bytes) -> bytes`

Maps `<dir>/<name>.trn.md` to `<dir>/.trn/<name>.trn`.

#### Contracts
- Assumes `len(spec_path) <= 4096`
- Guarantees `len(result) <= len(spec_path) + 8`

### `parse_i64_csv(raw: bytes) -> buf`

Parses comma-separated signed 64-bit integers into `[0, count, v0, ...]` or `[1, bad_start, bad_len]`.

#### Contracts
- Assumes `len(raw) <= 4096`
- Guarantees `len(result) >= 2`

### `format_check_summary(fn_count: int, effects: bytes, contract_count: int, checker_bytes: int, fuel: int, arena: int) -> bytes`

Formats the `terrane check` summary line.

#### Contracts
- Assumes `len(effects) <= 256`
- Guarantees `len(result) >= 20`

### `format_prove_summary(module: bytes, proved: int, total: int, vcgen_bytes: int, fuel: int, arena: int) -> bytes`

Formats the `terrane prove` summary line.

#### Contracts
- Assumes `len(module) <= 256`
- Guarantees `len(result) >= 20`

### `format_verify_summary(passed: bool, module: bytes, spec: bytes, proved: int, total: int, scenarios: int, wasm_bytes: int, peak_fuel: int, peak_arena: int) -> bytes`

Formats the `terrane verify` summary line.

#### Contracts
- Assumes `len(module) <= 256 && len(spec) <= 256`
- Guarantees `len(result) >= 16`

### `format_doc_summary(modules: int, plates: int, functions: int, out_dir: bytes) -> bytes`

Formats the `terrane doc` summary line.

#### Contracts
- Assumes `len(out_dir) <= 2048`
- Guarantees `len(result) >= 16`

### `format_plate_summary(name: bytes, merkle: bytes, perms: bytes, entrypoint: bytes, includes_csv: bytes, members_nul: bytes, member_count: int) -> bytes`

Formats the multi-line `terrane plate inspect` output.

#### Contracts
- Assumes `len(name) <= 256 && len(merkle) <= 128 && len(perms) <= 256 && len(entrypoint) <= 256 && len(includes_csv) <= 1024 && len(members_nul) <= 65536`
- Guarantees `len(result) >= 16`
