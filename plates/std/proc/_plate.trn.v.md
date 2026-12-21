# std/proc

Capability-confined cross-platform subprocess management plate (`std/proc/cmd`) providing piped
`stdin`/`stdout`/`stderr` streaming, one-shot output capture (`run_capture`), inherited-stdio
execution, process wait/kill, and NUL-delimited `argv` builders backed by `eff proc` across Linux
(`x86_64`, `aarch64`), macOS (`arm64`), and Windows (`x86_64`).

## Permissions
- Only: `alloc, proc`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
