# ext/webwasm

Zero-dependency browser WebAssembly runtime bridge for running Z3-verified, zero-import Terrane
(`Only: alloc`) `.wasm` modules directly in the browser — usable standalone with any HTTP server
or wired directly into **Pave** (`ext/pave`).

Automatically handles `WebAssembly.instantiateStreaming`, Terrane packed `(ptr << 32) | len`
`bytes` & `i64` ABI marshaling, and automatic `__terrane_heap_ptr` arena reset after every call
so browser Wasm calls run at 60 FPS with zero linear-memory leaks.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
