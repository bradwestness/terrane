# greeter/main

Executable Plate entrypoint greeting the supplied target name (or `"Terrane"` when invoked
with no arguments) over `std/io/console`.

## Permissions
- Only: `alloc, io`

## Dependencies
- `std` (allow: `alloc, io`)

## Limits
- Wasm size: <= 4 KB
- Memory: <= 4 KB
- Fuel: <= 10,000
- Overflow: checked

## Functions

### `main(args: bytes) -> int`

Prints `"Hello, <name>!\n"` using the first argument (or `"Terrane"` when `args` is empty)
and returns exit code `0`.

- Param `args`: Newline-separated CLI arguments forwarded by `terrane run -- <args...>`.

#### Contracts
- Returns `result == 0`

#### Examples
| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| "World" | 0 | "Hello, World!\n" |
