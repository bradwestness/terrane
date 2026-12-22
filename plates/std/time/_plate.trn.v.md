# std/time

Virtualized wall-clock & hardware monotonic clock host plate (`now_ms`, `now_ns`, `mono_ns`,
`mono_ms`, `elapsed_ms`, `elapsed_ns`, `mono_elapsed_ns`, `mono_elapsed_ms`, `deadline_reached`,
`mono_deadline_reached`, `sleep_ms`).

## Permissions
- Only: `clock`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 0 B
- Fuel: <= 1,000
- Overflow: checked
