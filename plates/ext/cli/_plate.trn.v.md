# ext/cli

First-party, Z3-verified opinionated CLI application batteries built strictly on `std/cli/args`,
`std/io/console`, `std/io/term`, and `std/json`:
- `ext/cli/app` (`Only: alloc, io`) — standard `--help`/`--version`/unknown-flag handling,
  multi-word positional joining, validated TCP port parsing, and styled command error reporting
- `ext/cli/table` (`Only: alloc`) — auto-aligned text table formatter with RFC 8259 JSON and
  RFC 4180 CSV output switching (`text` | `json` | `csv`)
- `ext/cli/ui` (`Only: alloc, io`) — TTY-aware progress bar & spinner rendering plus interactive
  prompts (`prompt_text`, `prompt_confirm`, `prompt_select`, `prompt_password`)
- `ext/cli/complete` (`Only: alloc`) — declarative shell completion generator for `bash`, `zsh`,
  `fish`, and `powershell`

## Permissions
- Only: `alloc, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/json` (allow: `alloc`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
