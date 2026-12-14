# std/io/console

UTF-8 console output primitives (`print`, `println`, `print_i64`, `println_i64`, `print_kv`)
built on zero-alloc `std/core/fmt` and virtualized `io.write_bytes`.

## Permissions
- Only: `alloc, io`

## Dependencies
- `std/core` (allow: none)

## Limits
- Wasm size: <= 2 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## `print(msg: bytes) -> unit`

## `println(msg: bytes) -> unit`

## `print_i64(v: int) -> unit`

## `println_i64(v: int) -> unit`

## `print_kv(label: bytes, v: int) -> unit`
