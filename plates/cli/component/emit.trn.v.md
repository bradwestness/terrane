# cli/component/emit

Self-hosted WebAssembly Component Model binary emitter (`\0asm\x0d\x00\x01\x00`) parsing
Terrane Core Wasm imports/exports and serialized IR type/function metadata, resolving
Canonical ABI layouts, and assembling validated Component binaries with typed WIT capability imports.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/component` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `emit_component(req_tlv: bytes) -> bytes`

Wraps a Terrane Core WebAssembly binary and its serialized IR metadata (`req_tlv`) into a
WebAssembly Component Model binary. Returns `[0x00][component_wasm...]` on success or
`[0x01][utf8_error_message...]` on error.

- Given `len(req_tlv) <= 67108864`
- Returns `len(result) >= 1`
