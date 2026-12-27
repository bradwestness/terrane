# host_telemetry/main

Cross-platform Host Telemetry desktop controller built on `ffi/pave_desktop/app` and compile-time
verified `views/dashboard.html` + `views/partials/metrics.html`, wiring Z3-verified
`host_telemetry/core` analytics, SVG sparklines, and hysteresis/cooldown alerts to live
`ffi/{telemetry,dialog,keychain,sqlite}` OS bindings.

## Permissions
- Only: `alloc, io, clock, fs, ffi`

## Dependencies
- `host_telemetry/core` (allow: `alloc`)
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `ext/pave` (allow: `alloc`)
- `ffi/pave_desktop/app` (allow: `alloc, clock, ffi`)
- `ffi/telemetry` (allow: `alloc, ffi`)
- `ffi/dialog` (allow: `alloc, ffi`)
- `ffi/keychain` (allow: `alloc, ffi`)
- `ffi/sqlite` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Overflow: checked

## Behavior

### `main() -> int`
Entrypoint supporting headless single-shot sampling/export (`--once`, `--export-svg <path>`,
`--export-csv <path>`, `--export-db <path>`) and interactive desktop tray + WebView popup mode
(`--desktop`, optionally bounded by `--max-ticks <N>` for automated headless verification).
- Unchecked: `interactive desktop FFI entrypoint (tray, webview, notify, dialog, keychain, telemetry, sqlite)`
