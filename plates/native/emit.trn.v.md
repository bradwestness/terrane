# native/emit

Self-hosted dual-target native AOT compiler emitting directly executable Apple Silicon ARM64
Mach-O (`emit_native_macho_arm64`) and static Linux x86-64 ELF64 (`emit_native_elf64_x86_64`)
binaries directly from Terrane `.trn` S-expression source (zero Rust, zero C compiler, zero
external linker, zero `codesign`).

Supports module `const` declarations (decimal, `0x...` hex with `_`, and `bytes` string constants),
`struct` (`new`, `get`, `set_field`), `enum` (`make`, `match` with unit/payload bindings & `_`),
`switch` (`case`/`default`), multi-function calls & recursion (up to 32 args), `let`/`let_mut`/`set`,
`add`/`sub`/`mul`/`div`/`rem`/`neg`/`bnot`/`band`/`bor`/`bxor`/`shl`/`shr`/`shr_s`/`shr_u`,
`eq`/`ne`/`lt`/`le`/`gt`/`ge`, `and`/`or`/`not`, `select`, `if`/`elif`/`else`,
`while`/`break`/`continue`, `do`, `ret`, `assert`, kernel `SYS_mmap` 16 MiB bump-arena allocation
(`alloc`, `alloc_bytes`, `len`, `load`, `store`, `load_u8`, `store_u8`, `copy_bytes`, zero-copy
`subslice_bytes`/`subslice_buf`, `arena_scope`), first-class string literal `bytes` expressions,
dynamic `(host io.write_bytes <expr>)`, `(host io.write_i64 <expr>)`, `(host io.write_err <expr>)`,
`(host io.args)`, `(host io.read_stdin)`, and direct-kernel POSIX file syscalls
(`(host fs.write_bytes <path> <data>)`, `(host fs.read_bytes <path>)`, `(host fs.exists <path>)`,
`(host fs.delete <path>)`, `(host fs.mkdir <path>)`, `(host fs.chmod_exec <path>)`, `(host fs.list <dir>)`, `(host fs.exec <path>)`, `(host fs.exec_args <path> <argv_nul>)`, `(host net.tcp_listen <ip_u32> <port>)`, `(host net.tcp_accept <fd>)`, `(host net.tcp_read <fd> <max>)`, `(host net.tcp_write <fd> <bytes>)`, `(host net.tcp_close <fd>)`, and in-memory KV `(host db.{has,get,put,delete})`), `_start` CLI argument forwarding into `(fn main (params (ref args bytes)))`, and direct-kernel Z3 SMT subprocess proofs
(`(host smt.z3 <smt2>)` via POSIX `pipe`+`fork`+`dup2`+`execve`+`wait4`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `native` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Invariants
- `EmitState`: `len(st) == 64 and len(code) == 3145728 and len(ro) == 262144 and len(tables) == 163840`

## Behavior

### `emit_native_macho_arm64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a zero-arg `main` entrypoint into a standalone self-signed
Apple Silicon ARM64 Mach-O executable. Returns `[0][macho_bytes]` on success or `[1][utf8_error]`
on parse/compile failure.

- Given `len(source) <= 3145728`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `emit_native_elf64_x86_64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a zero-arg `main` entrypoint into a standalone static
Linux x86-64 ELF64 executable. Returns `[0][elf64_bytes]` on success or `[1][utf8_error]`
on parse/compile failure.

- Given `len(source) <= 3145728`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |
