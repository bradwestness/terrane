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
- Wasm size: <= 64 KB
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
