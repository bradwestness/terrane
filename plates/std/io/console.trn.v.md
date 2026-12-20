# std/io/console

UTF-8 console output primitives (`print`, `println`, `eprint`, `eprintln`, `print_i64`, `println_i64`, `print_kv`)
built on zero-alloc `std/core/fmt` and virtualized `io.write_bytes` / `io.write_err`.

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 4 KB

## Behavior

### `print(msg: bytes) -> unit`

Writes UTF-8 bytes `msg` directly to `stdout` without a trailing newline.

| msg | stdout |
| --- | --- |
| "" | "" |
| "terrane" | "terrane" |

### `println(msg: bytes) -> unit`

Writes UTF-8 bytes `msg` followed by a newline (`\n`) to `stdout`.

| msg | stdout |
| --- | --- |
| "" | "\n" |
| "hello" | "hello\n" |

### `eprint(msg: bytes) -> unit`

Writes UTF-8 bytes `msg` directly to `stderr` without a trailing newline.

### `eprintln(msg: bytes) -> unit`

Writes UTF-8 bytes `msg` followed by a newline (`\n`) to `stderr`.

### `print_i64(v: int) -> unit`

Formats signed 64-bit integer `v` in decimal and writes it to `stdout`.

| v | stdout |
| --- | --- |
| 0 | "0" |
| 42 | "42" |
| -12345 | "-12345" |

### `println_i64(v: int) -> unit`

Formats signed 64-bit integer `v` in decimal followed by a newline (`\n`) and writes it to `stdout`.

| v | stdout |
| --- | --- |
| 0 | "0\n" |
| -99 | "-99\n" |

### `print_kv(label: bytes, v: int) -> unit`

Writes a formatted `label=value\n` telemetry line to `stdout`.

| label | v | stdout |
| --- | --- | --- |
| "samples" | 12 | "samples=12\n" |
| "delta" | -7 | "delta=-7\n" |
