# tools/plate_link/serve_synth

Standalone HTTP/1.1 TCP server wrapper synthesis for `## Routes` Plates, shared by
`terrane-build` (`terrane build <routes-plate> --native -o <bin>`) and `terrane-net`
(`terrane serve <routes-plate>`). Generates a native `main` using `std/http/serve` (keep-alive,
chunked transfer, RFC 9112 smuggling defense), `cli/http/dispatch`, and runtime `--host` /
`--port` / `--help` CLI flags.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `cli/argv` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/spec` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/overlay` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `srv_parse_u16_port(s: bytes) -> int`

Parses an unsigned 16-bit decimal port string (`"0"`..`"65535"`, returning `8080` for empty bytes
or `-1` on invalid input).

- Returns `result >= -1 and result <= 65535`

| s | returns |
| --- | --- |
| "" | 8080 |
| "0" | 0 |
| "8080" | 8080 |
| "65535" | 65535 |
| "65536" | -1 |
| "abc" | -1 |

### `srv_parse_ipv4(s: bytes) -> int`

Parses an IPv4 dotted-quad or `"localhost"` (or empty bytes -> `127.0.0.1`) into host-order u32,
or `-1` on invalid input.

- Returns `result >= -1`

| s | returns |
| --- | --- |
| "" | 2130706433 |
| "localhost" | 2130706433 |
| "127.0.0.1" | 2130706433 |
| "0.0.0.0" | 0 |
| "999.0.0.1" | -1 |

### `synthesize_routes_server(target: bytes, host_str: bytes, ip_port: int, unlink_self: bool, verify_flag: bool) -> bytes`

Resolves `target` as a `## Routes` Plate, validates its route table, optionally runs `terrane-verify`
when `verify_flag` is `true`, splices a native `std/http/serve` + `cli/http/dispatch` entrypoint
with runtime `--host` / `--port` / `--help` flags, dependency-links the resulting module, and
returns `[u32 mk16_len][mk16][linked_trn_source]` on success or empty bytes on error.

- Returns `len(result) >= 0`
