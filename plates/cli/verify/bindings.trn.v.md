# cli/verify/bindings

Whole-pipeline self-hosted compile-time dependency injection (`## Interface` + `## Bindings`)
resolver and behavioral-subtyping verifier. Walks direct and transitive dependencies across
capability-confined filesystem roots, composes ancestor `_plate.trn.v.md` ceilings, enforces
capability and export-signature subtyping, links target dependencies via `cli/plate/linker`,
proves interface contracts via `cli/verify/driver::run_compile_verify` (`wasm.exec` + `smt.solve`),
and synthesizes read-only VFS overlays for `cli/plate/linker::link_module`.

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/spec` (allow: `alloc`)
- `cli/verify/bindings_codec` (allow: `alloc`)
- `cli/verify/driver` (allow: `alloc, fs, smt, wasm`)

## Limits
- Overflow: checked

## Behavior

### `resolve_interface_bindings(req_tlv: bytes) -> bytes`

Resolves and verifies all `## Interface` bindings reachable from `req_tlv`
(`[u32 root_count][u32 consumer_src_len][consumer_src][u32 dep_count]([u32 pl][plate])*[u32 bind_count]([u32 il][iface][u32 tl][target])*`).
Returns `[0x00][u32 overlay_count]([u32 kl][key][u32 vl][val])*` on success, or
`[0x01][u32 fail_count]([u32 sl][stage][u32 ml][msg][u32 wcnt]([u32 kl][k][u32 vl][v])*)*` on error.

- Given `len(req_tlv) <= 8388608`
- Returns `len(result) >= 1`

| req_tlv | returns |
| --- | --- |
| b"" | b"\x01\x01\x00\x00\x00\x0c\x00\x00\x00dependencies\x19\x00\x00\x00truncated binding request\x00\x00\x00\x00" |
| b"\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00" |
