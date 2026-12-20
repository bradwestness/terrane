# hello_world

Practical Hello World module using static UTF-8 string literals (WebAssembly Section 11 Data)
and the least-privilege `io.write_bytes` host capability.

## Permissions
- Only: `io`

## Constants
- `MAX_TIMES = 10`
- `GREETING = "Hello, Terrane!\n"`

## Limits
- Wasm size: <= 1 KB
- Memory: <= 64 KB
- Fuel: <= 10,000

## Behavior

### `greet(times: int) -> int`

Writes `GREETING` to host `stdout` `times` times and returns the number of greetings written.

- Param `times`: Number of times to emit the greeting (`1..=MAX_TIMES`).

- Given `1 <= times <= MAX_TIMES`
- Returns `result == times`

| times | returns | stdout |
| --- | --- | --- |
| 1 | 1 | GREETING |
| 3 | 3 | "Hello, Terrane!\nHello, Terrane!\nHello, Terrane!\n" |

### `banner() -> bytes`

Returns the static UTF-8 `GREETING` banner slice directly from Wasm linear-memory data.

| returns |
| --- |
| GREETING |
