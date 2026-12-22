# ext/browser

Zero-dependency browser WebAssembly runtime bridge for running Z3-verified Terrane (`Only: alloc`
and `Only: alloc, dom`) `.wasm` modules directly in the browser — usable standalone with any HTTP
server or wired directly into **Pave** (`ext/pave`).

Automatically handles packed `(ptr << 32) | len` `bytes` & `i64` ABI marshaling, the full `dom.*`
Wasm host import namespace, `__indirect_function_table` closure invocation, explicit capability-scoped
JS interop (`opts.js`), and automatic `__terrane_heap_ptr` arena reset for stateless `Only: alloc`
modules.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
