# cli/plate/grpc_synth

Compile-time `.proto` / `## Grpc` stub and server dispatcher synthesizer for Plates declaring
`## Grpc` in `_plate.trn.v.md`. Validates `.proto` paths (rejecting path traversal), parses
Proto3 `package`, `message`, and `service` / `rpc` definitions, enforces monotonic capability
attenuation (`Only: alloc` codecs when `ext/grpc` is not declared, full typed client stubs when
`ext/grpc` is declared), and synthesizes a cycle-free `<plate>/grpc_server` dispatcher module
with built-in Health Checking and Server Reflection whenever `->` handler bindings are present.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `manifest_grpc_flags(mraw: bytes, mbuf: buf) -> int`

Scans parsed `_plate.trn.v.md` manifest `(mraw, mbuf)` and returns a bitmask:
bit 0 (`1`) = declares `## Grpc` (`REC_GRPC = 51`),
bit 1 (`2`) = declares at least one `->` handler binding,
bit 2 (`4`) = declares `ext/grpc` (or `ext`) in `## Dependencies`.

### `synthesize_grpc(kind: int, ns: bytes, plate_name: bytes, plate_dir: bytes, mraw: bytes, mbuf: buf) -> bytes`

Synthesizes compile-time gRPC/Protobuf artifacts from `## Grpc` in `(mraw, mbuf)` where `kind`
selects `0` (`<plate>/grpc` spec), `1` (`<plate>/grpc` module), `2` (`<plate>/grpc` NUL-delimited
export list), `3` (`<plate>/grpc_server` spec), or `4` (`<plate>/grpc_server` module). Returns
`[0, bytes...]` on success or `[1, utf8_error...]` on validation failure.

- Returns `len(result) >= 1`
