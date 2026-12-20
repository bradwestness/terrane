# std/io/console

UTF-8 console I/O primitives (`print`, `println`, `eprint`, `eprintln`, `print_i64`, `println_i64`,
`print_kv`, `read_line`, `read_all`, `prompt`, `prompt_default`, `is_tty`, `is_stdin_tty`,
`is_stdout_tty`, `is_stderr_tty`, `env_get`) built on zero-alloc `std/core/fmt` and virtualized
`io.write_bytes` / `io.write_err` / `io.read_line` / `io.read_stdin` / `io.is_tty` / `io.env_get`.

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

### `read_line() -> bytes`

Reads a single UTF-8 line from `stdin` up to `\n` or EOF, stripping any trailing `\r\n` or `\n`.
Returns empty bytes (`""`) on EOF or a blank line.

### `read_all() -> bytes`

Reads all remaining bytes from `stdin` until EOF.

### `prompt(msg: bytes) -> bytes`

Writes `msg` to `stdout` without a trailing newline and reads a single line from `stdin` via `read_line`.

### `prompt_default(msg: bytes, default_val: bytes) -> bytes`

Writes `msg` to `stdout` without a trailing newline, reads a single line from `stdin`, trims leading
and trailing ASCII whitespace (` `, `\t`, `\r`, `\n`), and returns `default_val` if the trimmed input
is empty.

### `is_tty(fd: int) -> bool`

Returns `true` if standard stream `fd` (`0=stdin`, `1=stdout`, `2=stderr`) is attached to an
interactive terminal (TTY/ConPTY), and `false` for pipes, redirected files, Wasm sandboxes, or
out-of-range file descriptors.

### `is_stdin_tty() -> bool`

Returns `true` iff `stdin` (`fd = 0`) is attached to an interactive terminal.

### `is_stdout_tty() -> bool`

Returns `true` iff `stdout` (`fd = 1`) is attached to an interactive terminal.

### `is_stderr_tty() -> bool`

Returns `true` iff `stderr` (`fd = 2`) is attached to an interactive terminal.

### `env_get(name: bytes) -> bytes`

Reads process environment variable `name` (up to 255 bytes, no `=` or NUL) and returns its UTF-8
value bytes, or empty bytes (`""`) if unset, empty, invalid, or running in a sandboxed Wasm host.
