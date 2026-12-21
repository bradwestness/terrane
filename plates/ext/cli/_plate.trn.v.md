# ext/cli

First-party, Z3-verified opinionated CLI application helpers built strictly on `std/cli/args`,
`std/io/console`, and `std/io/term`: standard `--help`/`--version`/unknown-flag handling,
multi-word positional joining, validated TCP port parsing, and styled command error reporting.

## Permissions
- Only: `alloc, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
