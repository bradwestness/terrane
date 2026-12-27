# mobile_notes/main

Executable entrypoint for **Pave Mobile Notes** speaking the Base64-framed TLV command-buffer
protocol over stdin/stdout (`--mobile-stdio`) for Android `MainActivity.kt`, plus a `--selftest`
mode for native binary smoke checks.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `ext/pave` (allow: `alloc, io, fs`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ffi/pave_mobile` (allow: `alloc`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `main() -> int`
Runs `--selftest` when passed as the first CLI argument, or runs the Base64-framed TLV stdio
event loop (`--mobile-stdio` / default) until stdin EOF.
- Returns `result >= 0`
