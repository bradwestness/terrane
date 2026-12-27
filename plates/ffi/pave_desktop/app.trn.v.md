# ffi/pave_desktop/app

High-level cross-platform desktop application runtime unifying `ffi/webview`, `ffi/tray`,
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

## Invariants
- `DesktopApp`: `len(ev_buf) == 5`

## Behavior

### `desktop_app_config(app_id: bytes, title: bytes, icon_name: bytes, width: int, height: int) -> DesktopAppConfig`
Creates a `DesktopAppConfig` with sensible desktop defaults (`tray_mode = TRAY_MODE_OPTIONAL`,
`hide_on_close = true`, `initial_tooltip = title`).
- Given `len(app_id) <= 128 and len(title) <= 127 and len(icon_name) <= 128`
- Unchecked: `constructs DesktopAppConfig value`

### `desktop_app_bridge_script() -> bytes`
Returns the inline JavaScript WebView bridge from `ext/pave/webview::webview_bridge_js` defining
`window.paveSend`, declarative `pave-action` click/form dispatch, `window.__paveSwap`, and
`window.__paveTheme` over the bounded event ring with zero localhost HTTP server.
- Returns `len(result) > 0`

### `desktop_app_runtime_tags() -> bytes`
Returns the combined `<script>` tags (`ext/pave/webview::webview_runtime_tags`) bundling the
WebView `pave-action` / `__paveSwap` bridge and `ext/pave/components` Light-DOM Web Components
for single-tag `@raw(pave_runtime)` injection into compiled `views/*.html` templates.
- Returns `len(result) >= 512`

### `desktop_app_open(cfg: DesktopAppConfig) -> DesktopApp`
Initializes the OS tray icon, detects OS dark/light preference, creates the native WebView window,
synchronizes titlebar chrome, and wires hide-to-tray and WebView action callbacks into the bounded
event ring.
- Unchecked: `native OS desktop application lifecycle boundary`

### `desktop_app_is_running(app: DesktopApp) -> bool`
Returns `true` while the application loop should continue running (staying alive when hidden to the
system tray if `hide_on_close` is enabled and a tray is active).
- Unchecked: `inspects DesktopApp running and native window state`

### `desktop_app_is_dark(app: DesktopApp) -> bool`
Returns `true` when the active OS color scheme is dark mode.
- Unchecked: `inspects DesktopApp theme state`

### `desktop_app_last_action(app: DesktopApp) -> bytes`
Returns the most recently received WebView or tray menu action token (e.g. `"export-csv"`).
- Unchecked: `inspects DesktopApp last_action field`

### `desktop_app_action_name(app: DesktopApp) -> bytes`
Returns the action name before any `?payload` delimiter from `app.last_action`.
- Unchecked: `extracts action name via ext/pave/webview`

### `desktop_app_action_payload(app: DesktopApp) -> bytes`
Returns the optional payload after `?` from `app.last_action` (empty bytes when absent).
- Unchecked: `extracts action payload via ext/pave/webview`

### `desktop_app_load_html(app: DesktopApp, html: bytes) -> bool`
Loads inline Pave HTML content into the application WebView.
- Given `len(html) <= 65535`
- Unchecked: `native OS WebView HTML load boundary`

### `desktop_app_eval_js(app: DesktopApp, script: bytes) -> bool`
Evaluates incremental JavaScript DOM patches inside the live WebView.
- Given `len(script) <= 65535`
- Unchecked: `native OS WebView JavaScript eval boundary`

### `desktop_app_swap(app: DesktopApp, target_id: bytes, fragment_html: bytes) -> bool`
Swaps a compiled partial HTML fragment into `#<target_id>` inside the live WebView via
`ext/pave/webview::webview_swap_js` while preserving `[pave-preserve]` elements.
- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Unchecked: `native OS WebView partial HTML fragment swap boundary`

### `desktop_app_swap_outer(app: DesktopApp, target_id: bytes, fragment_html: bytes) -> bool`
Replaces `#<target_id>` (`outerHTML`) inside the live WebView with a compiled partial HTML fragment.
- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Unchecked: `native OS WebView outerHTML fragment swap boundary`

### `desktop_app_set_text(app: DesktopApp, target_id: bytes, text: bytes) -> bool`
Updates the `textContent` of `#<target_id>` inside the live WebView safely.
- Given `len(target_id) <= 128 and len(text) <= 4096`
- Unchecked: `native OS WebView textContent update boundary`

### `desktop_app_sync_theme(app: DesktopApp) -> bool`
Synchronizes the WebView document's `data-theme` attribute (`dark` / `light`) with `app.is_dark`.
- Unchecked: `native OS WebView theme sync boundary`

### `desktop_app_set_tooltip(app: DesktopApp, tip: bytes) -> bool`
Updates the live system tray tooltip / menu bar title.
- Given `len(tip) <= 127`
- Unchecked: `native OS tray tooltip update boundary`

### `desktop_app_set_visible(app: DesktopApp, visible: bool) -> unit`
Shows/focuses or hides the application window and updates `app.visible`.
- Unchecked: `native OS window visibility boundary`

### `desktop_app_notify(app: DesktopApp, title: bytes, body: bytes, critical: bool) -> bool`
Sends a native OS desktop notification.
- Given `len(title) <= 255 and len(body) <= 1024`
- Unchecked: `native OS notification boundary`

### `desktop_app_save_file(app: DesktopApp, title: bytes, default_name: bytes) -> bytes`
Opens a native OS Save File dialog and returns the chosen path (or `""` if cancelled).
- Given `len(title) <= 256 and len(default_name) <= 256`
- Unchecked: `native OS Save File dialog boundary`

### `desktop_app_poll_event(app: DesktopApp) -> int`
Pumps native UI events, D-Bus SNI/DBusMenu/Portal events, and the bounded native FFI event ring
(`hide-on-close`, WebView JS actions, macOS tray click, Windows `WndProc`), returning the next
`APP_EVENT_*` code (`0..=6`).
- Returns `result >= 0 and result <= 6`
- Unchecked: `native OS unified event pump boundary`

### `desktop_app_pump_sleep_ms(app: DesktopApp, total_ms: int) -> int`
Sleeps up to `total_ms` (`0..=60000`) in responsive 50 ms slices while pumping `desktop_app_poll_event`,
returning immediately if any non-zero `APP_EVENT_*` occurs.
- Given `total_ms >= 0 and total_ms <= 60000`
- Returns `result >= 0 and result <= 6`
- Unchecked: `native OS responsive sleep-and-pump loop`

### `desktop_app_close(app: DesktopApp) -> unit`
Gracefully tears down the desktop notification handle, tray icon, and native WebView window.
- Unchecked: `native OS desktop application teardown boundary`
