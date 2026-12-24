# ffi

Quarantined, opt-in capability-gated dynamic C FFI plate (`Only: alloc, ffi`) providing P/Invoke-style
runtime shared-library loading (`dlopen`/`dlsym`/`dlclose` on Linux & macOS,
`LoadLibraryA`/`GetProcAddress`/`FreeLibrary` on Windows), typed C ABI call wrappers (`ffi/cabi`),
and real-world native library bindings (`ffi/sqlite`).

Keeping C FFI quarantined under `plates/ffi/` ensures `plates/std/` and `plates/ext/` remain
mechanically incapable of invoking `ffi.*` intrinsics; consumers must explicitly opt into `ffi` in
both their own `## Permissions` and dependency `allow:` clauses, and every spec using `ffi` is flagged
as an unverified TCB boundary in VerifiedMark reports.

## Permissions
- Only: `alloc, ffi`

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked
