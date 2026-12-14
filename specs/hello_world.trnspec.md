# hello_world

Practical Hello World module using static UTF-8 string literals (WebAssembly Section 11 Data)
and the least-privilege `io.write_bytes` host capability.

## Permissions
- Only: `io`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## `greet(times: int) -> int`
- Given `1 <= times <= 10`
- Returns `result == times`

### Examples
| times | returns | stdout |
| --- | --- | --- |
| 1 | 1 | "Hello, Terrane!\n" |
| 3 | 3 | "Hello, Terrane!\nHello, Terrane!\nHello, Terrane!\n" |

## `banner() -> bytes`

### Examples
| returns |
| --- |
| "Hello, Terrane!\n" |
