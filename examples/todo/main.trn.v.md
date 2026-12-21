# todo/main

Dual-mode entrypoint for `todo`: exposes shared Z3-verified domain logic and durable
`std/db/file_store` persistence simultaneously as a TTY-styled CLI (`add`, `list`, `toggle`,
`delete`, `stats`) via `std/cli/args` + `std/io/term` and as a standalone constant-memory
HTTP/1.1 keep-alive server (`serve`) serving a live HTMX + Pico CSS web app and JSON REST API
via `std/http/serve` inside per-connection `(arena_scope ...)`.

## Permissions
- Only: `alloc, io, fs, clock, net`

## Dependencies
- `std` (allow: `alloc, io, fs, clock, net`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `main(args: string) -> int`

Parses NUL-delimited CLI arguments `args` supporting `--help`/`-h`, `--version`/`-V`, `--db`/`-d`
(default `"todos.tkv"`), CLI subcommands (`add`, `list`, `toggle`, `delete`, `stats`), and
`serve [--host <ipv4>] [--port <0..65535>]`. Returns exit code `0` on success, `1` on runtime/I/O
errors, or `2` on invalid CLI arguments.

- Param `args`: NUL-delimited CLI arguments forwarded by `terrane run -- ...` or OS `argv`.
- Returns `result == 0 or result == 1 or result == 2`

| args | returns | stdout |
| --- | --- | --- |
| "--version" | 0 | "todo 0.1.0\n" |
| "-V" | 0 | "todo 0.1.0\n" |
| "bogus-cmd" | 2 | "" |
