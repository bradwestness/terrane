# greeter/main

Standalone CLI greeter supporting TTY-aware interactive prompts & ANSI styling via `std/io/term`
when no `NAME` argument is supplied, flags (`--help`, `--version`, `--loud`/`-l`), options
(`--greeting`/`-g`, `--count`/`-n`), `--` end-of-options, positional name arguments, and strict
unknown-flag validation backed by `std/cli/args`, `std/io/console`, and `std/io/term`.

## Dependencies
- `std` (allow: `alloc, io`)

## Behavior

### `main(args: string) -> int`

Parses NUL-delimited CLI arguments `args`, reads a name via `std/io/term::prompt_tty` when no
positional `NAME` is supplied (on a live TTY, shows a dim interactive banner, cyan name prompt,
and `std/io/term::confirm` yes/no loudness prompt; when piped, reads silently and defaults to
`"Terrane"` on blank input / EOF), prints the formatted greeting line(s) to `stdout` (styled when
`stdout` is a TTY, plain when piped), and returns exit code `0` on success or `2` on invalid flags.

- Param `args`: NUL-delimited CLI arguments forwarded by `terrane run -- ...` or OS `argv`.
- Returns `result == 0 or result == 2`

| args | returns | stdout |
| --- | --- | --- |
| "" | 0 | "Hello, Terrane!\n" |
| "Alice" | 0 | "Hello, Alice!\n" |
| "World" | 0 | "Hello, World!\n" |
| "--version" | 0 | "greeter 0.1.0\n" |
| b"--greeting\x00Howdy\x00Alice" | 0 | "Howdy, Alice!\n" |
| b"-g\x00Hi\x00--loud\x00Alice" | 0 | "HI, ALICE!\n" |
| b"-n\x002\x00Bob" | 0 | "Hello, Bob!\nHello, Bob!\n" |
| b"--count=2\x00-l\x00Terrane" | 0 | "HELLO, TERRANE!\nHELLO, TERRANE!\n" |
| b"--\x00-Alice" | 0 | "Hello, -Alice!\n" |
| "--bogus" | 2 | "" |
