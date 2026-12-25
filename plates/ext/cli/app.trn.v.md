# ext/cli/app

Opinionated CLI application boilerplate helpers over `std/cli/args`, `std/io/console`, and
`std/io/term`.

## Permissions
- Only: `alloc, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 200,000
- Overflow: checked

## Guidance
- Start every CLI `main` with `handle_common_flags(args, KNOWN_FLAGS, VALUE_FLAGS, version, usage)` (handles `--help`/`-h`/`--version`/`-V`/unknown flags), `require_port` for TCP ports, and `die_unknown_cmd` for unrecognized subcommands.

## Behavior

### `handle_common_flags(args: bytes, known_flags: bytes, value_flags: bytes, version_line: bytes, usage_text: bytes) -> int`

Handles standard CLI preamble flags: prints `usage_text` and returns `0` on `--help`/`-h`, prints
`version_line` and returns `0` on `--version`/`-V`, prints a styled unknown-flag error to stderr
and returns `2` if any unknown flag is present, or returns `-1` when execution should proceed.

- Returns `result == -1 or result == 0 or result == 2`

### `join_positionals(args: bytes, start_idx: int, value_flags: bytes) -> bytes`

Joins positional CLI arguments starting at `start_idx` (up to 32 words) separated by single spaces,
returning empty bytes if fewer than `start_idx + 1` positionals are present.

| args | start_idx | value_flags | returns |
| --- | --- | --- | --- |
| b"now\x00New\x00York" | 1 | "--db" | "New York" |
| b"--db\x00a.tkv\x00add\x00Buy\x00milk" | 1 | "--db" | "Buy milk" |
| b"now" | 1 | "--db" | "" |

### `require_port(args: bytes, long_flag: bytes, short_flag: bytes, default_port: int) -> int`

Parses TCP port option (`default_port` if omitted), printing a styled stderr error and returning
`-1` if outside `0..=65535`.

- Returns `-1 <= result <= 65535`

### `die_unknown_cmd(cmd: bytes) -> int`

Prints a styled `error: unknown command '<cmd>' (try --help)` message to stderr and returns `2`.

- Returns `result == 2`
