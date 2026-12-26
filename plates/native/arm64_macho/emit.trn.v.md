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
- Wasm size: <= 120 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Behavior

### `emit_native_macho_arm64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a `main` entrypoint into a standalone self-signed
Apple Silicon ARM64 Mach-O executable. Returns `[0][macho_bytes]` on success or `[1][utf8_error]`
on parse/compile failure.

- Given `len(source) <= 4194303`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `prepare_harness_a64_macho(source: bytes) -> native/common/state::EmitState`

Compiles a Terrane harness module into an `EmitState` (`st[1] == 1` on success) for streaming code appending.

- Given `len(source) <= 4194303`

### `prepare_harness_a64_macho_prof(source: bytes) -> native/common/state::EmitState`

Compiles a Terrane harness module with `SIGPROF` and arena allocation profiling enabled (`--profile`) for streaming Wasm library appending.

- Given `len(source) <= 4194303`
- Returns `len(result.st) >= 0`

### `finalize_harness_a64_macho(ctx: native/common/state::EmitState, final_code: bytes) -> bytes`

Re-patches `ADRP+ADD` rodata relocations in `final_code` and packs the final self-signed Apple Silicon ARM64 Mach-O binary.

- Given `len(final_code) <= 65011712`
- Returns `len(result) >= 1`

### `emit_native_macho_arm64_prof(source: bytes) -> bytes`

Compiles a Terrane `.trn` module for macOS ARM64 with built-in `SIGPROF` sampling (via
`libSystem.B.dylib` `_sigaction`) and exact arena allocation profiling enabled (`--profile`).

- Given `len(source) <= 4194303`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `emit_native_macho_arm64_opts(source: bytes, flags: int) -> bytes`

Compiles a Terrane `.trn` module for macOS ARM64 with option flags (`flags & 1` enables `--profile`, `flags & 2` enables fallback runtime bounds checks for unverified `--no-verify` builds).

- Given `len(source) <= 4194303`
- Returns `len(result) >= 1`

| source | flags | returns |
| --- | --- | --- |
| "" | 2 | "\x01native_emit: missing (module ...)" |

### `prepare_harness_a64_macho_opts(source: bytes, flags: int) -> native/common/state::EmitState`

Compiles a Terrane harness module for macOS ARM64 with option flags (`flags & 1` enables `--profile`, `flags & 2` enables fallback runtime bounds checks) for streaming Wasm library appending.

- Given `len(source) <= 4194303`
- Returns `len(result.st) >= 0`
