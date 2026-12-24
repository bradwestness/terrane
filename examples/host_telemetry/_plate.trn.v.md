# host_telemetry

Cross-platform Host Telemetry Tray & WebView sample (`examples/host_telemetry`) demonstrating
Terrane's **Verified Pure Core + Quarantined Desktop FFI Shell** architecture across Linux, macOS,
and Windows:
- **`host_telemetry/core` (`Only: alloc`, ZERO `ffi`):** 100% Z3-verified threshold alert FSM with
  hysteresis & cooldown (mathematically proved flap-free), XSS-safe SVG area sparkline renderer,
  Pave HTML desktop dashboard renderer, compact tray tooltip formatter, and CSV snapshot exporter.
- **`host_telemetry/main` (`Only: alloc, io, clock, fs, ffi`):** Thin native desktop shell wiring
  live `ffi/telemetry` probes, `ffi/tray`, `ffi/webview`, `ffi/notify`, `ffi/dialog`,
  `ffi/keychain`, and `ffi/sqlite` snapshots (supporting both `--desktop` GUI mode and `--once`
  headless snapshot mode).

## Permissions
- Only: `alloc, io, clock, fs, ffi`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `ffi/cabi` (allow: `alloc, ffi`)
- `ffi/telemetry` (allow: `alloc, ffi`)
- `ffi/tray` (allow: `alloc, ffi`)
- `ffi/webview` (allow: `alloc, ffi`)
- `ffi/notify` (allow: `alloc, ffi`)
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
