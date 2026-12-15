# greeter/main

Greets the supplied name (or `"Terrane"` when invoked with no arguments) on the console.

## Permissions
- Only: `console`

## Dependencies
- `std` (allow: `console`)

## Behavior

### `main(args: text) -> int`

Prints `"Hello, <name>!\n"` using the supplied argument (or `"Terrane"` when empty)
and returns exit code `0`.

- Param `args`: Optional name forwarded by `terrane run -- <name>`.
- Guarantees `result == 0`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| "World" | 0 | "Hello, World!\n" |
