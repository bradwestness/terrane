# native/arm64_macho/emit

Apple Silicon ARM64 Mach-O (`aarch64-apple-darwin`) direct-kernel native AOT compiler.
Composes `native/common/{state,a64_isa,macho}` with macOS Darwin ARM64 syscall stubs
(`svc #0x80`) for `io.*`, `fs.*`, `smt.z3`, `net.tcp_*`, and `db.*`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 136 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Behavior

### `emit_native_macho_arm64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a `main` entrypoint into a standalone self-signed
Apple Silicon ARM64 Mach-O executable. Returns `[0][macho_bytes]` on success or `[1][utf8_error]`
on parse/compile failure.

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `prepare_harness_a64_macho(source: bytes) -> native/common/state::EmitState`

Compiles a Terrane harness module into an `EmitState` (`st[1] == 1` on success) for streaming code appending.

- Given `len(source) <= 8388607`

### `prepare_harness_a64_macho_prof(source: bytes) -> native/common/state::EmitState`

Compiles a Terrane harness module with `SIGPROF` and arena allocation profiling enabled (`--profile`) for streaming Wasm library appending.

- Given `len(source) <= 8388607`
- Returns `len(result.st) >= 0`

### `finalize_harness_a64_macho(ctx: native/common/state::EmitState, final_code: bytes) -> bytes`

Re-patches `ADRP+ADD` rodata relocations in `final_code` and packs the final self-signed Apple Silicon ARM64 Mach-O binary.

- Given `len(final_code) <= 65011712`
- Returns `len(result) >= 1`

### `emit_native_macho_arm64_prof(source: bytes) -> bytes`

Compiles a Terrane `.trn` module for macOS ARM64 with built-in `SIGPROF` sampling (via
`libSystem.B.dylib` `_sigaction`) and exact arena allocation profiling enabled (`--profile`).

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `emit_native_macho_arm64_opts(source: bytes, flags: int) -> bytes`

Compiles a Terrane `.trn` module for macOS ARM64 with option flags (`flags & 1` enables `--profile`, `flags & 2` enables fallback runtime bounds checks for unverified `--no-verify` builds).

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | flags | returns |
| --- | --- | --- |
| "" | 2 | "\x01native_emit: missing (module ...)" |

### `prepare_harness_a64_macho_opts(source: bytes, flags: int) -> native/common/state::EmitState`

Compiles a Terrane harness module for macOS/iOS ARM64 with option flags (`flags & 1` enables `--profile`, `flags & 2` enables fallback runtime bounds checks, `flags & 4` enables iOS in-process static-library mode exporting `_pave_ios_main`) for streaming Wasm library appending.

- Given `len(source) <= 8388607`
- Returns `len(result.st) >= 0`

### `finalize_harness_ios_archive_a64_macho(ctx: native/common/state::EmitState, final_code: bytes, platform: int) -> bytes`

Appends the register-preserving `_trn_ios_svc` POSIX bridge trampoline, rewrites every `svc #0x80`
instruction in `final_code` to `bl _trn_ios_svc` (leaving zero raw syscall instructions in the
object), re-patches `ADRP+ADD` rodata relocations, and packs a relocatable Mach-O `MH_OBJECT`
wrapped in a BSD `ar` static archive (`libpave_app.a`) for `platform` (`1`=macOS, `2`=iOS device,
`7`=iOS Simulator).

- Given `len(final_code) <= 65011584 and (platform == 1 or platform == 2 or platform == 7)`
- Returns `len(result) >= 1`

### `emit_native_ios_archive_arm64_opts(source: bytes, flags: int, platform: int) -> bytes`

Compiles a Terrane `.trn` module with a `main` entrypoint into an App-Store-compliant, zero-`svc`
in-process ARM64 Mach-O static archive (`libpave_app.a`) exporting `_pave_ios_main(in_fd, out_fd, envp)`.
Returns `[0][ar_bytes]` on success or `[1][utf8_error]` on failure.

- Given `len(source) <= 8388607 and (platform == 1 or platform == 2 or platform == 7)`
- Returns `len(result) >= 1`

| source | flags | platform | returns |
| --- | --- | --- | --- |
| "" | 0 | 2 | "\x01native_emit: missing (module ...)" |
