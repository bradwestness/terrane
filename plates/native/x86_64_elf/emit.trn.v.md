# native/x86_64_elf/emit

Static Linux x86-64 ELF64 (`x86_64-unknown-linux-gnu`) direct-kernel native AOT compiler.
Composes `native/common/{state,x64_isa,elf64}` with Linux x86-64 `syscall` stubs for
`io.*`, `fs.*`, `smt.z3`, `net.tcp_*`, and `db.*`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `native/common` (allow: `alloc`)

## Limits
- Wasm size: <= 132 KB
- Memory: <= 16 MB
- Fuel: <= 200,000,000
- Overflow: checked

## Behavior

### `emit_native_elf64_x86_64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with a `main` entrypoint into a standalone static
Linux x86-64 ELF64 executable. Returns `[0][elf64_bytes]` on success or `[1][utf8_error]`
on parse/compile failure.

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `prepare_harness_x64_elf(source: bytes) -> native/common/state::EmitState`

Compiles a Terrane harness module into an `EmitState` (`st[1] == 1` on success) for streaming code appending.

- Given `len(source) <= 8388607`

### `prepare_harness_x64_elf_prof(source: bytes) -> native/common/state::EmitState`

Compiles a Terrane harness module with `SIGPROF` and arena allocation profiling enabled (`--profile`) for streaming Wasm library appending.

- Given `len(source) <= 8388607`
- Returns `len(result.st) >= 0`

### `finalize_harness_x64_elf(ctx: native/common/state::EmitState, final_code: bytes) -> bytes`

Re-patches rodata relocations in `final_code` and packs the final static Linux x86-64 ELF64 binary.

- Given `len(final_code) <= 67108864`
- Returns `len(result) >= 1`

### `emit_native_elf64_x86_64_prof(source: bytes) -> bytes`

Compiles a Terrane `.trn` module with built-in `SIGPROF` sampling and exact arena allocation
profiling enabled (`--profile`). Normal builds use `emit_native_elf64_x86_64` with zero overhead.

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `emit_native_elf64_x86_64_opts(source: bytes, flags: int) -> bytes`

Compiles a Terrane `.trn` module with option flags (`flags & 1` enables `--profile`, `flags & 2` enables fallback runtime bounds checks for unverified `--no-verify` builds, `flags & 4` emits an Android/Linux in-process JNI `ET_DYN` shared library `libpave_app.so`).

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | flags | returns |
| --- | --- | --- |
| "" | 2 | "\x01native_emit: missing (module ...)" |

### `emit_native_elf64_x86_64_so(source: bytes) -> bytes`

Compiles a Terrane `.trn` module into a 16 KB page-aligned Linux/Android x86-64 ELF64 `ET_DYN`
shared library (`libpave_app.so`) exporting `Java_dev_terrane_pave_PaveNative_runCore(env, cls, in_fd, out_fd, env_fd)`.

- Given `len(source) <= 8388607`
- Returns `len(result) >= 1`

| source | returns |
| --- | --- |
| "" | "\x01native_emit: missing (module ...)" |

### `prepare_harness_x64_elf_opts(source: bytes, flags: int) -> native/common/state::EmitState`

Compiles a Terrane harness module with option flags (`flags & 1` enables `--profile`, `flags & 2` enables fallback runtime bounds checks) for streaming Wasm library appending.

- Given `len(source) <= 8388607`
- Returns `len(result.st) >= 0`
