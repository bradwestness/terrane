# std/alloc/byte_buf

Growable `ByteBuf` struct and bulk `memory.copy` byte-buffer helpers.

## Limits
- Wasm size: <= 2 KB
- Fuel: <= 10,000
- Overflow: checked

## Invariants
- `ByteBuf`: `0 <= count <= len(data)`

## Guidance
- Binary wire-protocol builder with big-endian/little-endian integer encoders (`u16`/`u32`/`u64`); prefer for binary framing (Postgres, Kafka, BSON, Protobuf, TLS) over manual byte shifting.

## Behavior

### `with_capacity(cap: int) -> ByteBuf`

Allocates an empty growable `ByteBuf` with initial backing capacity `cap`.

- Param `cap`: Initial byte capacity (`>= 0`).
- Given `0 <= cap <= 65536`

### `append_bytes(b: ByteBuf, src: bytes) -> int`

Appends `src` into `b` (auto-growing backing storage via bulk `memory.copy` as needed) and returns the new byte length.

- Param `b`: Mutable `ByteBuf` target.
- Param `src`: Byte slice to append.
- Given `b.count + len(src) <= 67108864`
- Returns `result == b.count`

### `concat_three(a: bytes, b: bytes, c: bytes) -> bytes`

Concatenates three byte slices into a single arena-allocated byte buffer using bulk `memory.copy`.

- Given `len(a) + len(b) + len(c) <= 67108864`
- Returns `len(result) == (len(a) + len(b)) + len(c)`

| a | b | c | returns |
| --- | --- | --- | --- |
| "" | "" | "" | "" |
| "ter" | "ra" | "ne" | "terrane" |
| "foo" | "" | "bar" | "foobar" |

#### Fuzz (25 runs, `a`: bytes(0..=32), `b`: bytes(0..=32), `c`: bytes(0..=32))
- `len(concat_three(a, b, c)) == (len(a) + len(b)) + len(c)`

### `repeat_byte(byte: int, count: int) -> bytes`

Allocates a `count`-byte buffer filled with the low 8 bits of `byte`.

- Given `0 <= count <= 65536`
- Returns `len(result) == count`
- When `0 <= byte <= 255`, returns `forall(k, 0, count, load_u8(result, k) == byte)`

| byte | count | returns |
| --- | --- | --- |
| 0x41 | 0 | "" |
| 0x41 | 4 | "AAAA" |
| 0xFF | 3 | b"\xff\xff\xff" |

### `slice_copy(src: bytes, start: int, length: int) -> bytes`

Copies `src[start..start+length]` into a fresh tightly sized `bytes` buffer via bulk `memory.copy`.

- Given `0 <= start <= len(src) and 0 <= length <= len(src) - start and length <= 67108864`
- Returns `len(result) == length`

| src | start | length | returns |
| --- | --- | --- | --- |
| "terrane" | 0 | 7 | "terrane" |
| "terrane" | 3 | 4 | "rane" |
| "terrane" | 7 | 0 | "" |
| "" | 0 | 0 | "" |
