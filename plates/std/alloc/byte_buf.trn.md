# std/alloc/byte_buf

Growable `ByteBuf` struct and bulk `memory.copy` byte-buffer helpers.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 256 KB
- Fuel: <= 10,000
- Overflow: checked

## Functions

### `with_capacity(cap: int) -> ByteBuf`

Allocates an empty growable `ByteBuf` with initial backing capacity `cap`.

- Param `cap`: Initial byte capacity (`>= 0`).

#### Contracts
- Given `0 <= cap <= 65536`

### `append_bytes(b: ByteBuf, src: bytes) -> int`

Appends `src` into `b` (auto-growing backing storage via bulk `memory.copy` as needed) and returns the new byte length.

- Param `b`: Mutable `ByteBuf` target.
- Param `src`: Byte slice to append.

#### Contracts
- Given `0 <= b.count <= len(b.data) && b.count + len(src) <= 67108864`
- Returns `result == b.count`

### `concat_three(a: bytes, b: bytes, c: bytes) -> bytes`

Concatenates three byte slices into a single arena-allocated byte buffer using bulk `memory.copy`.

#### Contracts
- Given `len(a) + len(b) + len(c) <= 67108864`
- Returns `len(result) == (len(a) + len(b)) + len(c)`

#### Examples
| a | b | c | returns |
| --- | --- | --- | --- |
| "" | "" | "" | "" |
| "ter" | "ra" | "ne" | "terrane" |
| "foo" | "" | "bar" | "foobar" |

#### Property (25 runs, `a`: bytes len `0..=32`, `b`: bytes len `0..=32`, `c`: bytes len `0..=32`)
- `len(concat_three(a, b, c))` == `(len(a) + len(b)) + len(c)`

### `repeat_byte(byte: int, count: int) -> bytes`

Allocates a `count`-byte buffer filled with the low 8 bits of `byte`.

#### Contracts
- Given `0 <= count <= 65536`
- Returns `len(result) == count && ((0 <= byte && byte <= 255) => forall(k, 0, count, load_u8(result, k) == byte))`

#### Examples
| byte | count | returns |
| --- | --- | --- |
| 0x41 | 0 | "" |
| 0x41 | 4 | "AAAA" |
| 0xFF | 3 | b"\xff\xff\xff" |
