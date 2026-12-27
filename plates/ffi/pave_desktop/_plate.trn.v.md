# ffi/pave_desktop

**Pave Desktop** — the paved path for zero-Electron desktop applications in Terrane across Linux,
macOS, and Windows. Builds directly on compile-time `views/*.html`, pure `ext/pave/webview`, and
quarantined `plates/ffi/*` OS bindings (`ffi/webview`, `ffi/tray`, `ffi/notify`, `ffi/dialog`,
`ffi/cabi`) with zero bundled browser engines, zero localhost HTTP servers, and a bounded
non-re-entrant event ring:

- `ffi/pave_desktop/app` — ergonomic cross-platform desktop controller runtime (`DesktopAppConfig`,
  `DesktopApp`, `desktop_app_runtime_tags`, `desktop_app_swap`, hide-to-tray on close, live OS
  light/dark chrome sync, zero-HTTP WebView `pave-action` dispatch, native tray/menu bar, desktop
  notifications, and Save dialogs).

Quarantined under `plates/ffi/` so `plates/std/` and `plates/ext/` remain 100% `ffi`-free.

## Permissions
- Only: `alloc, clock, ffi`

## Dependencies
- `std/time` (allow: `clock`)
- `ext/pave` (allow: `alloc`)
- `ffi/cabi` (allow: `alloc, ffi`)
- `ffi/webview` (allow: `alloc, ffi`)
- `ffi/tray` (allow: `alloc, ffi`)
- `ffi/notify` (allow: `alloc, ffi`)
- `ffi/dialog` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Overflow: checked
