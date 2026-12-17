# cli/verify/bindings_codec

Pure binary TLV codecs, export-signature and capability-ceiling checkers, VFS overlay
synthesizers, and `run_compile_verify` SMT-report decoders supporting compile-time DI
(`## Interface` + `## Bindings`) in `cli/verify/bindings`.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_spec_for_binding(spec_md: bytes) -> bytes`

Hydrates `spec_md` via `cli/spec/hydrate::parse_spec_full` and extracts a compact binding
summary TLV (`[0x00][u8 is_iface][i64 cap_flags][i64 max_wasm][i64 max_arena][i64 max_fuel][u8 smt_explicit][u8 smt_bits][u32 name_l][name][u32 deps_l][deps_tlv][u32 invs_l][invs_tlv][u32 exps_l][exports_tlv]`),
where `invs_tlv` and `exports_tlv` are already formatted for `spec_verify.wasm`, or `[0x01][u32 msg_l][msg]`.

- Given `len(spec_md) <= 4194304`
- Returns `len(result) >= 1`

### `seek_mod_functions(tlv: bytes) -> int`

Skips the module header, structs, enums, and constants in a `cli/spec/ir_meta::parse_module_meta`
TLV payload and returns the byte offset of `fn_count`, or `-1` if malformed.

- Returns `-1 <= result <= len(tlv)`

### `check_binding_signatures(iface_exps_tlv: bytes, target_mod_tlv: bytes, iface_ns: bytes, target_ns: bytes) -> bytes`

Verifies that every export in `iface_exps_tlv` exists in `target_mod_tlv` (`cli/spec/ir_meta` TLV)
with identical parameter names, parameter types, and return type. Returns `[0x00]` on match or
`[0x01][u32 fail_cnt]([u32 stg_l][stg][u32 msg_l][msg][u32 0])*` on mismatch.

- Given `len(iface_exps_tlv) <= 1048576 and len(target_mod_tlv) <= 4194304 and len(iface_ns) <= 256 and len(target_ns) <= 256`
- Returns `len(result) >= 1`

### `check_linked_caps(mod_tlv: bytes, iface_cap_flags: int, iface_ns: bytes, target_ns: bytes) -> bytes`

Checks every function's declared effect bitmask in `mod_tlv` against `iface_cap_flags` using
`compiler/plate_linker::check_module_caps`. Returns `[0x00]` if all functions stay within the
interface ceiling, or `[0x01][u32 fail_cnt]([u32 stg_l][stg][u32 msg_l][msg][u32 0])*`.

- Given `len(mod_tlv) <= 4194304 and len(iface_ns) <= 256 and len(target_ns) <= 256`
- Returns `len(result) >= 1`

### `synthesize_overlay_files(iface_raw: bytes, target_deps_tlv: bytes, target_mod_raw: bytes, iface_ns: bytes) -> bytes`

Synthesizes the VFS overlay `.trn.v.md` (replacing `## Interface` with `## Behavior` and
prepending any target `## Dependencies`) and renamed `.trn` module (`(module <iface_ns> ...)`)
into `[u32 spec_l][overlay_spec][u32 mod_l][renamed_mod]`.

- Given `len(iface_raw) <= 4194304 and len(target_deps_tlv) <= 1048576 and len(target_mod_raw) <= 4194304 and len(iface_ns) <= 256`
- Returns `len(result) >= 8`

| iface_raw | target_deps_tlv | target_mod_raw | iface_ns | returns |
| --- | --- | --- | --- | --- |
| "# a/i\n## Interface\n### `f() -> int`\n" | b"\x00\x00\x00\x00" | "(module b/t (fn f (ret i64) (body (ret 1))))" | "a/i" | b"\x23\x00\x00\x00# a/i\n## Behavior\n### `f() -> int`\n\x2c\x00\x00\x00(module a/i (fn f (ret i64) (body (ret 1))))" |

### `decode_binding_cv_result(cv_resp: bytes, iface_ns: bytes, target_ns: bytes) -> bytes`

Decodes a `cli/verify/driver::run_compile_verify` response for behavioral subtyping into `[0x00]`
(all obligations proved) or `[0x01][u32 fail_cnt]([u32 stg_l][stg][u32 msg_l][msg][u32 wcnt]([u32 kl][k][u32 vl][v])*)*`.

- Given `len(cv_resp) <= 16777216 and len(iface_ns) <= 256 and len(target_ns) <= 256`
- Returns `len(result) >= 1`
