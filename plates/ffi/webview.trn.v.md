# ffi/webview

Capability-gated dynamic C FFI binding to native OS system WebViews (`Only: alloc, ffi`) for
tiny native Pave desktop application shells with zero bundled browser engine:
- **Linux (`libwebkit2gtk-4.1.so.0` / `libwebkit2gtk-4.0.so.37` + `libgtk-3.so.0`):**
  `gtk_init_check`, `gtk_window_new`, `gtk_window_set_title`, `gtk_window_set_default_size`,
  `webkit_web_view_new`, `webkit_web_view_load_uri`, `webkit_web_view_load_html`,
  `gtk_container_add`, `gtk_widget_show_all`, `gtk_main_iteration_do`
- **macOS (`libobjc.A.dylib` + `WebKit.framework` + `AppKit.framework`):** `NSWindow` + `WKWebView`
  (`loadHTMLString:baseURL:` / `loadRequest:`) via Objective-C runtime `objc_msgSend`
- **Windows (`WebView2Loader.dll` / `Shell32.dll`):** `CreateCoreWebView2EnvironmentWithOptions`
  discovery plus zero-dependency Edge WebView2 app-mode launch (`ShellExecuteA` with `msedge.exe --app=<url>`)

## Constants
- `WEBVIEW_BACKEND_NONE = 0`
- `WEBVIEW_BACKEND_WEBKITGTK = 1`
- `WEBVIEW_BACKEND_WKWEBVIEW = 2`
- `WEBVIEW_BACKEND_WIN32 = 3`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `WebViewWindow`: `len(syms) == 26`

## Behavior

### `webview_clamp_dim(v: int) -> int`
Clamps a window width or height into `240..=3840` pixels.
- Returns `240 <= result <= 3840`

| v | returns |
| --- | --- |
| 100 | 240 |
| 960 | 960 |
| 9999 | 3840 |

### `webview_edge_app_args(url: bytes) -> bytes`
Builds safe Edge `--app=<url>` CLI arguments for Windows `ShellExecuteA` WebView launch, returning
`""` if `url` does not start with `http://` or `https://`.
- Given `len(url) <= 2048`
- Returns `len(result) >= 0`

| url | returns |
| --- | --- |
| "http://127.0.0.1:8080/" | "--app=http://127.0.0.1:8080/" |
| "https://localhost:8443/dash" | "--app=https://localhost:8443/dash" |
| "javascript:alert(1)" | "" |

### `webview_open_lib(lib_path: bytes) -> WebViewWindow`
Loads the host OS WebView shared library (`libwebkit2gtk-4.1.so.0`, `libobjc.A.dylib` +
`WebKit.framework`, or `WebView2Loader.dll` / `Shell32.dll` when `lib_path` is empty).
- Given `len(lib_path) <= 4096`
- Unchecked: `dynamic C FFI OS WebView boundary`

### `webview_open() -> WebViewWindow`
Auto-discovers and loads the host OS WebView backend.
- Unchecked: `dynamic C FFI OS WebView boundary`

### `webview_is_ready(w: WebViewWindow) -> bool`
Returns `true` iff `w` loaded a valid native WebView backend.
- Unchecked: `inspects FFI handle fields on WebViewWindow`

### `webview_backend(w: WebViewWindow) -> int`
Returns `WEBVIEW_BACKEND_WEBKITGTK` (`1`), `WEBVIEW_BACKEND_WKWEBVIEW` (`2`),
`WEBVIEW_BACKEND_WIN32` (`3`), or `WEBVIEW_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on WebViewWindow`

### `webview_create_window(w: WebViewWindow, title: bytes, width: int, height: int) -> bool`
Creates and shows a native OS window hosting a system WebView (`width` and `height` clamped to
`240..=3840`). Returns `true` on success (returns `false` cleanly on headless displays).
- Given `len(title) <= 256`
- Unchecked: `dynamic C FFI OS WebView window creation boundary`

### `webview_load_url(w: WebViewWindow, url: bytes) -> bool`
Navigates the WebView to `url` (must start with `http://` or `https://`).
- Given `len(url) <= 2048`
- Unchecked: `dynamic C FFI OS WebView navigation boundary`

### `webview_load_html(w: WebViewWindow, html: bytes, base_url: bytes) -> bool`
Loads inline Pave HTML content `html` directly into the WebView with `base_url`.
- Given `len(html) <= 65535 and len(base_url) <= 1024`
- Unchecked: `dynamic C FFI OS WebView HTML load boundary`

### `webview_pump_once(w: WebViewWindow, blocking: bool) -> bool`
Pumps one iteration of the native UI event loop (`gtk_main_iteration_do` on Linux, `NSApplication`
`nextEventMatchingMask:untilDate:inMode:dequeue:` on macOS).
- Unchecked: `dynamic C FFI OS WebView event loop boundary`

### `webview_is_open(w: WebViewWindow) -> bool`
Returns `true` while the native OS WebView window remains open and visible (`gtk_widget_get_visible`
on Linux, `[NSWindow isVisible]` on macOS).
- Unchecked: `dynamic C FFI OS WebView visibility query`

### `webview_set_app_id(w: WebViewWindow, app_id: bytes) -> unit`
Sets the platform application identifier (`g_set_prgname` on Linux Wayland/X11) so desktop shells
match the window to its `.desktop` launcher and icon.
- Given `len(app_id) <= 128`
- Unchecked: `dynamic C FFI OS WebView app_id boundary`

### `webview_set_icon_name(w: WebViewWindow, icon_name: bytes) -> unit`
Sets the native window icon from the desktop icon theme (`gtk_window_set_icon_name` on Linux).
- Given `len(icon_name) <= 128`
- Unchecked: `dynamic C FFI OS WebView window icon boundary`

### `webview_set_dark_theme(w: WebViewWindow, is_dark: bool) -> unit`
Synchronizes native window chrome and WebView canvas background with OS dark/light mode
(`gtk-application-prefer-dark-theme` + `webkit_web_view_set_background_color` on Linux;
`NSWindow.appearance` + `backgroundColor` on macOS).
- Unchecked: `dynamic C FFI OS WebView theme chrome boundary`

### `webview_set_visible(w: WebViewWindow, visible: bool) -> unit`
Shows and focuses (`gtk_widget_show_all` + `gtk_window_present` / `makeKeyAndOrderFront:`) or
hides (`gtk_widget_hide` / `orderOut:`) the native WebView window.
- Unchecked: `dynamic C FFI OS WebView visibility toggle boundary`

### `webview_eval_js(w: WebViewWindow, script: bytes) -> bool`
Evaluates JavaScript directly inside the live WebView (`webkit_web_view_evaluate_javascript` on
Linux, `evaluateJavaScript:completionHandler:` on macOS) for flicker-free incremental DOM updates.
- Given `len(script) <= 65535`
- Unchecked: `dynamic C FFI OS WebView JavaScript eval boundary`

### `webview_close(w: WebViewWindow) -> unit`
Destroys the native window, clears handles, and unloads non-GLib shared libraries (retaining
WebKitGTK/GTK3 resident on Linux because GLib/GObject libraries register process-global static
GTypes/GQuarks and cannot be safely `dlclose`'d).
- Unchecked: `dynamic C FFI OS WebView teardown boundary`
