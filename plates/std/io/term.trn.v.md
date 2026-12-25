# std/io/term

Ergonomic TTY-aware terminal helpers built on `std/io/console` and `std/core/fmt`. Automatically
emits ANSI SGR styles (`\x1b[<code>m...\x1b[0m`) and interactive prompts when attached to a live
terminal, honoring `NO_COLOR`, `CLICOLOR_FORCE`, and `TERM=dumb`, while degrading cleanly to plain,
unpolluted output when piped or redirected.

## Constants
- `STYLE_BOLD = 1`
- `STYLE_DIM = 2`
- `STYLE_RED = 31`
- `STYLE_GREEN = 32`
- `STYLE_YELLOW = 33`
- `STYLE_BLUE = 34`
- `STYLE_MAGENTA = 35`
- `STYLE_CYAN = 36`

## Dependencies
- `std/core` (allow: `pure`)
- `std/io/console` (allow: `alloc, io`)

## Limits
- Wasm size: <= 6 KB

## Guidance
- Styled ANSI terminal output (`println_bold`, `println_info`, `println_dim`, `eprintln_err`); prefer `eprintln_err` over raw `io.write_err` for user-facing CLI errors.

## Behavior

### `use_color(fd: int) -> bool`

Returns `true` iff ANSI color styling should be emitted on stream `fd` (`1=stdout`, `2=stderr`):
1. If `NO_COLOR` is set and non-empty, returns `false`.
2. Else if `CLICOLOR_FORCE` is set, non-empty, and not `"0"`, returns `true`.
3. Else if `TERM` equals `"dumb"`, returns `false`.
4. Otherwise returns `is_tty(fd)`.

### `print_styled(sgr: int, msg: bytes) -> unit`

Writes `msg` to `stdout`. When `use_color(1)` is `true` and `1 <= sgr <= 97`, wraps `msg` in
`\x1b[<sgr>m...\x1b[0m`; otherwise writes plain `msg` with no ANSI escape codes.

### `println_styled(sgr: int, msg: bytes) -> unit`

Writes `msg` to `stdout` via `print_styled` followed by a newline (`\n`).

### `eprint_styled(sgr: int, msg: bytes) -> unit`

Writes `msg` to `stderr`. When `use_color(2)` is `true` and `1 <= sgr <= 97`, wraps `msg` in
`\x1b[<sgr>m...\x1b[0m`; otherwise writes plain `msg` with no ANSI escape codes.

### `eprintln_styled(sgr: int, msg: bytes) -> unit`

Writes `msg` to `stderr` via `eprint_styled` followed by a newline (`\n`).

### `println_bold(msg: bytes) -> unit`

Writes a bold line to `stdout` when `stdout` is a TTY, or plain `msg` + `\n` when piped.

### `println_dim(msg: bytes) -> unit`

Writes a dim line to `stdout` when `stdout` is a TTY, or plain `msg` + `\n` when piped.

### `println_ok(msg: bytes) -> unit`

Writes a green status line to `stdout` when `stdout` is a TTY, or plain `msg` + `\n` when piped.

### `println_info(msg: bytes) -> unit`

Writes a cyan informational line to `stdout` when `stdout` is a TTY, or plain `msg` + `\n` when piped.

### `eprintln_warn(msg: bytes) -> unit`

Writes a yellow warning line to `stderr` when `stderr` is a TTY, or plain `msg` + `\n` when piped.

### `eprintln_err(msg: bytes) -> unit`

Writes a red error line to `stderr` when `stderr` is a TTY, or plain `msg` + `\n` when piped.

### `prompt_tty(msg: bytes, default_val: bytes) -> bytes`

Prompts interactively only when `stdin` is a TTY (styling `msg` in cyan when `stdout` is also a TTY),
then reads one line from `stdin`, trims leading and trailing ASCII whitespace, and returns
`default_val` if empty. When `stdin` is piped or redirected, reads and trims a line silently without
printing `msg` so piped `stdout` stays clean.

### `confirm(msg: bytes, default_yes: bool) -> bool`

Prompts for a yes/no confirmation when `stdin` is a TTY (`<msg> [Y/n]: ` if `default_yes` is `true`,
`<msg> [y/N]: ` if `false`), reads one line from `stdin`, trims leading ASCII whitespace, and returns
`true` on `y`/`Y`, `false` on `n`/`N`, or `default_yes` on empty/other input.
