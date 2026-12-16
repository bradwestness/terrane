# cli/mcp/proto

Self-hosted JSON-RPC 2.0 & MCP protocol parser, `initialize`/`tools/list` handler,
`tools/call` validator & TLV dispatcher, and response envelope serializer built on
`std/core/cursor`, `std/alloc/str_buf`, `std/alloc/str_map`, and `std/json/parser`.

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `mcp_route_line(line: bytes, version: bytes) -> bytes`

Parses a JSON-RPC 2.0 request line and returns a tagged action buffer (`out[0] == 0` to ignore a notification without `id`, `out[0] == 1` with a complete JSON-RPC 2.0 response line in `out[1..]`, or `out[0] == 2` with `[tool_id: u8, id_len: u32_le, id_raw, args_len: u32_le, args_raw]` for host tool dispatch).

- Given `len(line) <= 1048576 and len(version) <= 64`
- Returns `len(result) >= 1`

| line | version | returns |
| --- | --- | --- |
| "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}" | "0.1.0" | b"\x00" |
| "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}" | "0.1.0" | b"\x01{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"protocolVersion\":\"2024-11-05\",\"capabilities\":{\"tools\":{}},\"serverInfo\":{\"name\":\"terrane-oracle\",\"version\":\"0.1.0\"}}}" |
| "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"bogus\"}" | "0.1.0" | b"\x01{\"jsonrpc\":\"2.0\",\"id\":2,\"error\":{\"code\":-32601,\"message\":\"unknown method 'bogus'\"}}" |
| "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_check\"}}" | "0.1.0" | b"\x02\x03\x01\x00\x00\x003\x02\x00\x00\x00{}" |
| "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_run\",\"arguments\":{\"function\":\"inc\"}}}" | "0.1.0" | b"\x02\x08\x01\x00\x00\x004\x12\x00\x00\x00{\"function\":\"inc\"}" |
| "not json" | "0.1.0" | b"\x01{\"jsonrpc\":\"2.0\",\"id\":null,\"error\":{\"code\":-32700,\"message\":\"invalid JSON-RPC request\"}}" |

### `mcp_wrap_tool_result(id_raw: bytes, payload_text: bytes, is_error: bool) -> bytes`

Serializes a JSON-RPC 2.0 MCP `tools/call` response envelope (`isError: false` emits `payload_text` directly; `isError: true` wraps `{"error": ...}`).

- Given `len(id_raw) <= 256 and len(payload_text) <= 1048576`
- Returns `len(result) >= 16`

| id_raw | payload_text | is_error | returns |
| --- | --- | --- | --- |
| "1" | "{\"ok\":true}" | false | "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"{\\\"ok\\\":true}\"}],\"isError\":false}}" |
| "2" | "bad arg" | true | "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"content\":[{\"type\":\"text\",\"text\":\"{\\\"error\\\":\\\"bad arg\\\"}\"}],\"isError\":true}}" |

### `mcp_route_status(line: bytes, version: bytes) -> int`

Returns the action tag (`0` = ignore, `1` = respond directly, `2` = dispatch tool call) of `mcp_route_line`.

- Given `len(line) <= 1048576 and len(version) <= 64`
- Returns `0 <= result <= 2`

| line | version | returns |
| --- | --- | --- |
| "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}" | "0.1.0" | 1 |
| "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{}}" | "0.1.0" | 1 |
| "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_check\",\"arguments\":123}}" | "0.1.0" | 1 |
| "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"nope\"}}" | "0.1.0" | 1 |
| "{\"jsonrpc\":\"2.0\",\"id\":\"abc\",\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_prove_fn\",\"arguments\":{\"path\":\"a.trn\"}}}" | "0.1.0" | 2 |
| "{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":{\"name\":\"terrane_std_catalog\",\"arguments\":{\"filter\":\"alloc\"}}}" | "0.1.0" | 2 |
