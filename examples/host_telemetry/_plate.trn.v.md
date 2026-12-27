# host_telemetry

Cross-platform Host Telemetry Tray & WebView sample (`examples/host_telemetry`) demonstrating
Terrane's **Verified Pure Core + Quarantined Desktop FFI Shell** architecture across Linux, macOS,
and Windows:
- **`host_telemetry/core` (`Only: alloc`, ZERO `ffi`):** 100% Z3-verified threshold alert FSM with
  hysteresis & cooldown (mathematically proved flap-free), XSS-safe SVG area sparkline renderer,
  compact tray tooltip formatter, and CSV snapshot exporter (zero raw HTML/JS strings in `.trn`).
- **`views/dashboard.html` & `views/partials/metrics.html`:** Compile-time verified Pave HTML5
  templates using declarative `pave-action="export-csv"`, `<pave-copy>`, `<pave-hotkey>`, and
  `ext/pave/webview` (`desktop_app_runtime_tags` / `desktop_app_swap`).
- **`host_telemetry/main` (`Only: alloc, io, clock, fs, ffi`):** Thin Pave Desktop controller
  built on `ffi/pave_desktop/app` (unified event loop, hide-to-tray on close, live OS theme chrome,
  zero-HTTP WebView `pave-action` dispatch & partial fragment swaps, desktop notifications, native
  Save dialogs) plus live `ffi/telemetry`, `ffi/keychain`, and `ffi/sqlite` snapshots.

## Permissions
- Only: `alloc, io, clock, fs, ffi`

## App
- Id: `terrane-host-telemetry`
- Name: `Terrane Host Telemetry`
- Mode: `tray`
- Theme: `system`
- Window: `680x340`
- Categories: `System;Monitor;`
- SingleInstance: `true`
- Args: `--desktop`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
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
