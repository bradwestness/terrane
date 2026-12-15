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
- Overflow: checked

## Functions

### `print(msg: bytes) -> unit`

Writes UTF-8 bytes `msg` directly to `stdout` without a trailing newline.

#### Examples
| msg | stdout |
| --- | --- |
| "" | "" |
| "terrane" | "terrane" |

### `println(msg: bytes) -> unit`

Writes UTF-8 bytes `msg` followed by a newline (`\n`) to `stdout`.

#### Examples
| msg | stdout |
| --- | --- |
| "" | "\n" |
| "hello" | "hello\n" |

### `print_i64(v: int) -> unit`

Formats signed 64-bit integer `v` in decimal and writes it to `stdout`.

#### Examples
| v | stdout |
| --- | --- |
| 0 | "0" |
| 42 | "42" |
| -12345 | "-12345" |

### `println_i64(v: int) -> unit`

Formats signed 64-bit integer `v` in decimal followed by a newline (`\n`) and writes it to `stdout`.

#### Examples
| v | stdout |
| --- | --- |
| 0 | "0\n" |
| -99 | "-99\n" |

### `print_kv(label: bytes, v: int) -> unit`

Writes a formatted `label=value\n` telemetry line to `stdout`.

#### Examples
| label | v | stdout |
| --- | --- | --- |
| "samples" | 12 | "samples=12\n" |
| "delta" | -7 | "delta=-7\n" |
