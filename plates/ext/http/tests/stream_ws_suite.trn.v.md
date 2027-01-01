# ext/http/tests/stream_ws_suite

Native Terrane unit tests for `ext/http/stream` (SSE formatting/parsing, CR/LF injection
neutralization, RFC 7578 `multipart/form-data`) and `ext/http/ws` (FIPS 180-4 SHA-1, RFC 6455 §1.3
`Sec-WebSocket-Accept`, 7-bit/16-bit masked & unmasked framing, and upgrade detection).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/crypto` (allow: `alloc`)
- `ext/http` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Tests

### `test_sse_and_multipart_codecs() -> bool`

Verifies WHATWG SSE multi-line formatting/parsing, CR/LF injection stripping, comment lines,
incomplete frame detection (`need_more`), and RFC 7578 `multipart/form-data` boundary & part
iteration.

### `test_ws_sha1_and_framing() -> bool`

Verifies SHA-1 NIST vector (`"abc"`), exact RFC 6455 §1.3 `Sec-WebSocket-Accept` handshake key,
7-bit and 16-bit masked/unmasked RFC 6455 frame roundtrips, and `ws_is_upgrade_request`.

### `test_wave1c_ws_hardening() -> bool`

Verifies Wave 1C RFC 6455 WebSocket security hardening: rejects reserved opcodes, fragmented or
oversized (> 125 B) control frames, 1-byte CLOSE frames, and substring-spoofed Upgrade tokens.
