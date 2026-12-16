# cli/main

Executable entrypoint and unified self-hosted ABI for the `terrane` CLI and MCP oracle server,
composing `cli/argv/router`, `cli/mcp/proto`, and `std/io/console`.

## Permissions
- Only: `console`

## Dependencies
- `std` (allow: `alloc, io`)
- `cli/argv` (allow: `alloc`)
- `cli/mcp` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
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
