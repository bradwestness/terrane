# ffi/pave_desktop

**Pave Desktop** — the paved path for zero-Electron desktop applications in Terrane across Linux,
macOS, and Windows. Builds directly on compile-time `views/*.trn.html`, pure `ext/pave/{webview,storage}`,
and quarantined `plates/ffi/*` OS bindings (`ffi/webview`, `ffi/tray`, `ffi/notify`, `ffi/dialog`,
`ffi/keychain`, `ffi/cabi`) with zero bundled browser engines, zero localhost HTTP servers, and a
bounded non-re-entrant event ring:

- `ffi/pave_desktop/app` (`Only: alloc, clock, ffi`) — ergonomic cross-platform desktop controller
  runtime (`DesktopAppConfig`, `DesktopApp`, `desktop_app_runtime_tags`, `desktop_app_swap`,
  `desktop_app_swap_{append,prepend,oob}`, `desktop_app_toast`, `desktop_app_{open,save}_file`,
  `desktop_app_alert`, `desktop_app_clipboard_{get,set}`, `desktop_app_open_url`,
  `desktop_app_keychain_{get,set,delete}`, `desktop_app_set_title`, `desktop_app_focus`, dynamic
  custom tray menus, hide-to-tray on close, live OS light/dark chrome sync, and `APP_EVENT_OPEN_URI`).
- `ffi/pave_desktop/state` (`Only: alloc, io, fs`, zero `ffi`) — cross-platform persistent desktop
  state (`window.json` geometry in `PAVE_DATA_DIR`, OS autostart-at-login entries, and
  `SingleInstance` lock + URI/file-open forwarding).

Quarantined under `plates/ffi/` so `plates/std/` and `plates/ext/` remain 100% `ffi`-free.

## Permissions
- Only: `alloc, io, clock, fs, ffi`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/time` (allow: `clock`)
- `ext/pave` (allow: `alloc, io, fs`)
- `ffi/cabi` (allow: `alloc, ffi`)
- `ffi/webview` (allow: `alloc, ffi`)
- `ffi/tray` (allow: `alloc, ffi`)
- `ffi/notify` (allow: `alloc, ffi`)
- `ffi/dialog` (allow: `alloc, ffi`)
- `ffi/keychain` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 192 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Overflow: checked
