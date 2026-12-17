# cli/component/compose

Shared-nothing WebAssembly Component Model composition engine (`compose_components`), embedding
standalone Component Plates as isolated nested Components (Section 4), wiring provider exports and
forwarded Terrane WIT host capabilities into the consumer Component, and re-exporting the consumer's
typed WIT surface.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `cli/component` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `compose_components(req_tlv: bytes) -> bytes`

Composes a consumer Component with zero or more named provider Components encoded in TLV (`[u32le consumer_len][consumer_bytes][u32le prov_count]([u32le alias_len][alias][u32le bytes_len][bytes])*`). Returns `[0][composed_component_bytes]` on success or `[1][err_msg]` on error.

- Given `len(req_tlv) <= 33554432`
- Returns `len(result) >= 1`
