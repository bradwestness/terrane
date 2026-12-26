# pave_native/app

High-level cross-platform native desktop application runtime unifying `ffi/webview`, `ffi/tray`,
`ffi/notify`, `ffi/dialog`, and the bounded `ffi/cabi` native event ring into a single ergonomic
event loop.

## Constants
- `APP_EVENT_NONE = 0`
- `APP_EVENT_TOGGLE_WINDOW = 1`
- `APP_EVENT_ACTION = 2`
- `APP_EVENT_THEME_DARK = 3`
- `APP_EVENT_THEME_LIGHT = 4`
- `APP_EVENT_CLOSE = 5`
- `APP_EVENT_QUIT = 6`
- `TRAY_MODE_NONE = 0`
- `TRAY_MODE_OPTIONAL = 1`
- `TRAY_MODE_REQUIRED = 2`

## Permissions
- Only: `alloc, clock, ffi`

## Dependencies
- `std/time` (allow: `clock`)
- `ffi/cabi` (allow: `alloc, ffi`)
- `ffi/webview` (allow: `alloc, ffi`)
- `ffi/tray` (allow: `alloc, ffi`)
- `ffi/notify` (allow: `alloc, ffi`)
- `ffi/dialog` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `NativeApp`: `len(ev_buf) == 5`

## Behavior

### `native_app_config(app_id: bytes, title: bytes, icon_name: bytes, width: int, height: int) -> NativeAppConfig`
Creates a `NativeAppConfig` with sensible desktop defaults (`tray_mode = TRAY_MODE_OPTIONAL`,
`hide_on_close = true`, `initial_tooltip = title`).
- Given `len(app_id) <= 128 and len(title) <= 127 and len(icon_name) <= 128`
- Unchecked: `constructs NativeAppConfig value`

### `native_app_bridge_script() -> bytes`
Returns the inline JavaScript helper defining `window.paveSend(action)` so Pave HTML views can
dispatch native actions over the bounded event ring with zero localhost HTTP server.
- Returns `len(result) > 0`

### `native_app_open(cfg: NativeAppConfig) -> NativeApp`
Initializes the OS tray icon, detects OS dark/light preference, creates the native WebView window,
synchronizes titlebar chrome, and wires hide-to-tray and WebView action callbacks into the bounded
event ring.
- Unchecked: `native OS desktop application lifecycle boundary`

### `native_app_is_running(app: NativeApp) -> bool`
Returns `true` while the application loop should continue running (staying alive when hidden to the
system tray if `hide_on_close` is enabled and a tray is active).
- Unchecked: `inspects NativeApp running and native window state`

### `native_app_is_dark(app: NativeApp) -> bool`
Returns `true` when the active OS color scheme is dark mode.
- Unchecked: `inspects NativeApp theme state`

### `native_app_last_action(app: NativeApp) -> bytes`
Returns the most recently received WebView or tray menu action token (e.g. `"export-csv"`).
- Unchecked: `inspects NativeApp last_action field`

### `native_app_load_html(app: NativeApp, html: bytes) -> bool`
Loads inline Pave HTML content into the application WebView and injects `window.paveSend`.
- Given `len(html) <= 65535`
- Unchecked: `native OS WebView HTML load boundary`

### `native_app_eval_js(app: NativeApp, script: bytes) -> bool`
Evaluates incremental JavaScript DOM patches inside the live WebView.
- Given `len(script) <= 65535`
- Unchecked: `native OS WebView JavaScript eval boundary`

### `native_app_set_tooltip(app: NativeApp, tip: bytes) -> bool`
Updates the live system tray tooltip / menu bar title.
- Given `len(tip) <= 127`
- Unchecked: `native OS tray tooltip update boundary`

### `native_app_set_visible(app: NativeApp, visible: bool) -> unit`
Shows/focuses or hides the application window and updates `app.visible`.
- Unchecked: `native OS window visibility boundary`

### `native_app_notify(app: NativeApp, title: bytes, body: bytes, critical: bool) -> bool`
Sends a native OS desktop notification.
- Given `len(title) <= 255 and len(body) <= 1024`
- Unchecked: `native OS notification boundary`

### `native_app_save_file(app: NativeApp, title: bytes, default_name: bytes) -> bytes`
Opens a native OS Save File dialog and returns the chosen path (or `""` if cancelled).
- Given `len(title) <= 256 and len(default_name) <= 256`
- Unchecked: `native OS Save File dialog boundary`

### `native_app_poll_event(app: NativeApp) -> int`
Pumps native UI events, D-Bus SNI/DBusMenu/Portal events, and the bounded native FFI event ring
(`hide-on-close`, WebView JS actions, macOS tray click, Windows `WndProc`), returning the next
`APP_EVENT_*` code (`0..=6`).
- Returns `result >= 0 and result <= 6`
- Unchecked: `native OS unified event pump boundary`

### `native_app_pump_sleep_ms(app: NativeApp, total_ms: int) -> int`
Sleeps up to `total_ms` (`0..=60000`) in responsive 50 ms slices while pumping `native_app_poll_event`,
returning immediately if any non-zero `APP_EVENT_*` occurs.
- Given `total_ms >= 0 and total_ms <= 60000`
- Returns `result >= 0 and result <= 6`
- Unchecked: `native OS responsive sleep-and-pump loop`

### `native_app_close(app: NativeApp) -> unit`
Gracefully tears down the desktop notification handle, tray icon, and native WebView window.
- Unchecked: `native OS desktop application teardown boundary`
