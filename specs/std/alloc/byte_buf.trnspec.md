# std/alloc/byte_buf

Growable `ByteBuf` struct and bulk `memory.copy` byte-buffer helpers.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 256 KB
- Fuel: <= 10,000

## `concat_three(a: bytes, b: bytes, c: bytes) -> bytes`
- Returns `len(result) == (len(a) + len(b)) + len(c)`

### Examples
| a | b | c | returns |
| --- | --- | --- | --- |
| "" | "" | "" | "" |
| "ter" | "ra" | "ne" | "terrane" |
| "foo" | "" | "bar" | "foobar" |

## `repeat_byte(byte: int, count: int) -> bytes`
- Given `0 <= count <= 65536`
- Returns `len(result) == count`

### Examples
| byte | count | returns |
| --- | --- | --- |
| 0x41 | 0 | "" |
| 0x41 | 4 | "AAAA" |
| 0xFF | 3 | b"\xff\xff\xff" |
