# greeter/main

Greets the supplied name (or `"Terrane"` when invoked with no arguments) on the console.

## Dependencies
- `std` (allow: `alloc, io`)

## Behavior

### `main(args: string) -> int`

Prints `"Hello, <name>!\n"` using the supplied argument (or `"Terrane"` when empty)
and returns exit code `0`.

- Param `args`: Optional name forwarded by `terrane run -- <name>`.
- Returns `result == 0`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| "World" | 0 | "Hello, World!\n" |
