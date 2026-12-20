# greeter

Standalone capability-confined CLI application demonstrating `std/cli/args`, `std/io/console`,
`std/io/term` (TTY-aware prompts & ANSI styling), convention `main.trn.v.md` entrypoints, and
single-file native executable builds (`terrane build . --native -o greeter`).

## Permissions
- Only: `alloc, io`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 500,000
- Overflow: checked
