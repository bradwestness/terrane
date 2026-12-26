# native/x86_64_pe/emit

Windows x86-64 PE32+ (`x86_64-pc-windows-msvc`) native AOT compiler.
Composes `native/common/{state,x64_isa,pe64}` with Win64 ABI runtime stubs calling
`kernel32.dll` and `ws2_32.dll` via IAT for `io.*`, `fs.*`, `smt.z3`, `net.tcp_*`, and `db.*`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 112 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Behavior

### `emit_native_pe64_x86_64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a `main` entrypoint into a standalone Windows x86-64
PE32+ executable importing `kernel32.dll` and `ws2_32.dll` via IAT. Returns `[0][pe64_bytes]`
on success or `[1][utf8_error]` on parse/compile failure.

- Given `len(source) <= 4194303`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `prepare_harness_x64_pe(source: bytes) -> native/common/state::EmitState`

Compiles a Terrane harness module into an `EmitState` (`st[1] == 1` on success) for streaming code appending.

- Given `len(source) <= 4194303`

### `finalize_harness_x64_pe(ctx: native/common/state::EmitState, final_code: bytes) -> bytes`

Re-patches rodata and PE64 IAT relocations in `final_code` and packs the final Windows x86-64 PE32+ binary.

- Given `len(final_code) <= 67108864`
- Returns `len(result) >= 1`

### `emit_native_pe64_x86_64_opts(source: bytes, flags: int) -> bytes`

Compiles a Terrane `.trn` module for Windows x86-64 PE32+ with option flags (`flags & 2` enables fallback runtime bounds checks for unverified `--no-verify` builds).

- Given `len(source) <= 4194303`
- Returns `len(result) >= 1`

| source | flags | returns |
| --- | --- | --- |
| "" | 2 | "\x01native_emit: missing (module ...)" |

### `prepare_harness_x64_pe_opts(source: bytes, flags: int) -> native/common/state::EmitState`

Compiles a Terrane harness module for Windows x86-64 PE32+ with option flags (`flags & 2` enables fallback runtime bounds checks) for streaming Wasm library appending.

- Given `len(source) <= 4194303`
- Returns `len(result.st) >= 0`
