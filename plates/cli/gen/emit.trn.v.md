# cli/gen/emit

Deterministic, Z3-verified hub code generator for `terrane gen`. Consumes any validated `BDY1`
Boundary IR TLV (`cli/gen/ir`) and emits a complete, VerifiedMark-ready Plate bundle
(`_plate.trn.v.md`, `types.{trn.v.md,.trn}`, flavor-specific `repo` or `client`, offline `mock`,
and BLAKE3 drift lockfile `gen.lock`), plus `verify_drift_lock` for `terrane gen --check`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Behavior

### `emit_plate_bundle(ir: bytes) -> bytes`
Emits a deterministic File Bundle TLV (`[0x00][u32 file_cnt]([u32 plen][path][u32 blen][body])*`)
or structured error (`[0x01][msg]`) from validated `BDY1` Boundary IR `ir`.
- Returns `len(result) >= 1`

| ir | returns |
| --- | --- |
| "" | "\x01invalid Boundary IR header" |

### `verify_drift_lock(lock_text: bytes, schema_hash: bytes, files_tlv: bytes) -> bytes`
Verifies `gen.lock` against the live input schema BLAKE3 digest `schema_hash` and actual generated
file hashes encoded as `[u32 count]([u32 plen][path][u32 hlen][hex64])*`. Returns `"\x00"` when
clean, or `"\x01<reason>"` on schema or file drift.
- Returns `len(result) >= 1`

| lock_text | schema_hash | files_tlv | returns |
| --- | --- | --- | --- |
| "terrane-gen-lock/1\nschema_blake3 aaa\nfile a.trn bbb\n" | "aaa" | "\x01\x00\x00\x00\x05\x00\x00\x00a.trn\x03\x00\x00\x00bbb" | "\x00" |
| "terrane-gen-lock/1\nschema_blake3 aaa\nfile a.trn bbb\n" | "zzz" | "\x01\x00\x00\x00\x05\x00\x00\x00a.trn\x03\x00\x00\x00bbb" | "\x01schema_blake3 drifted (re-run terrane gen)" |
| "terrane-gen-lock/1\nschema_blake3 aaa\nfile a.trn bbb\n" | "aaa" | "\x01\x00\x00\x00\x05\x00\x00\x00a.trn\x03\x00\x00\x00ccc" | "\x01generated file drifted: a.trn" |
