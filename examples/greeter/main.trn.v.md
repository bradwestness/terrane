# greeter/main

Standalone CLI greeter supporting interactive terminal prompts when no `NAME` argument is supplied,
flags (`--help`, `--version`, `--loud`/`-l`), options (`--greeting`/`-g`, `--count`/`-n`), `--`
end-of-options, positional name arguments, and strict unknown-flag validation backed by
`std/cli/args` and `std/io/console`.

## Dependencies
- `std` (allow: `alloc, io`)

## Behavior

### `main(args: string) -> int`

Parses NUL-delimited CLI arguments `args`, prompts on `stdin` via `std/io/console::prompt_default`
when no positional `NAME` is supplied (defaulting to `"Terrane"` on blank input / EOF), prints the
formatted greeting line(s) to `stdout` (or usage/error messages), and returns exit code `0` on
success or `2` on invalid flags.

- Param `args`: NUL-delimited CLI arguments forwarded by `terrane run -- ...` or OS `argv`.
- Returns `result == 0 or result == 2`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "What is your name? [Terrane]: Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| "World" | 0 | "Hello, World!\n" |
| "--version" | 0 | "greeter 0.1.0\n" |
| b"--greeting\x00Howdy\x00Alice" | 0 | "Howdy, Alice!\n" |
| b"-g\x00Hi\x00--loud\x00Alice" | 0 | "HI, ALICE!\n" |
| b"-n\x002\x00Bob" | 0 | "Hello, Bob!\nHello, Bob!\n" |
| b"--count=2\x00-l\x00Terrane" | 0 | "HELLO, TERRANE!\nHELLO, TERRANE!\n" |
| b"--\x00-Alice" | 0 | "Hello, -Alice!\n" |
| "--bogus" | 2 | "" |
