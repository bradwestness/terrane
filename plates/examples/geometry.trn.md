# examples/geometry

Fixed-layout structs (including nested `Rect { origin: Point }`), in-place field mutation,
Z3-proved bulk Wasm 2.0 `memory.copy` (`copy_bytes`), and growable linear-memory arenas.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 4096 KB
- Fuel: <= 10,000

## Functions

### `shift_manhattan(x: int, y: int, dx: int, dy: int) -> int`

Translates a `Point(x, y)` by `(dx, dy)` in place and returns its Manhattan distance from the origin.

- Param `x`: Initial non-negative X coordinate.
- Param `y`: Initial non-negative Y coordinate.
- Param `dx`: Non-negative X delta.
- Param `dy`: Non-negative Y delta.

#### Contracts
- Given `x >= 0 && y >= 0 && dx >= 0 && dy >= 0`
- Returns `result == (x + dx) + (y + dy)`

#### Examples
| x | y | dx | dy | returns |
| --- | --- | --- | --- | --- |
| 0 | 0 | 3 | 4 | 7 |
| 10 | 20 | 5 | 7 | 42 |

### `rect_right_edge(x: int, y: int, w: int, h: int) -> int`

Constructs a nested `Rect { origin: Point(x, y), width: w, height: h }` and returns its right-hand X coordinate.

#### Contracts
- Given `w >= 0 && h >= 0`
- Returns `result == x + w`

#### Examples
| x | y | w | h | returns |
| --- | --- | --- | --- | --- |
| 10 | 5 | 25 | 12 | 35 |
| -4 | 0 | 10 | 3 | 6 |

### `concat_bytes(a: bytes, b: bytes) -> bytes`

Concatenates two byte slices into a freshly allocated buffer using Z3-proved bulk `memory.copy`.

#### Contracts
- Returns `len(result) == len(a) + len(b)`

#### Examples
| a | b | returns |
| --- | --- | --- |
| "Hello, " | "Terrane!" | "Hello, Terrane!" |
| "a|b" | "|c" | "a|b|c" |
| "" | "ok" | "ok" |

### `grow_arena_probe(kb: int) -> int`

Allocates a byte buffer of `kb * 1024` bytes to exercise growable linear-memory arenas and returns its exact byte length.

#### Contracts
- Given `1 <= kb <= 4096`
- Returns `result == kb * 1024`

#### Examples
| kb | returns |
| --- | --- |
| 64 | 65536 |
| 2048 | 2097152 |
