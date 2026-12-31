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
- `WEBVIEW_SLOT_CLOSE = 0`
- `WEBVIEW_SLOT_JS_ACTION = 1`
- `WEBVIEW_SLOT_WIN32_WNDPROC = 15`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `WebViewWindow`: `len(syms) == 48`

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

### `webview_extract_pave_action(uri: bytes) -> bytes`
Extracts the action token from a `#pave:<action>` or `#pave:<action>:<nonce>` fragment in `uri`,
capped at 64 bytes (or returns `""` if no `#pave:` marker is present).
- Given `len(uri) <= 4096`
- Returns `len(result) <= 64`

| uri | returns |
| --- | --- |
| "http://127.0.0.1/#pave:export-csv:1735" | "export-csv" |
| "http://127.0.0.1/#pave:refresh" | "refresh" |
| "http://127.0.0.1/" | "" |

#### Fuzz (10 runs, `uri`: bytes(0..=64))
- `len(webview_extract_pave_action(uri)) <= 64`

### `webview_hwnd(w: WebViewWindow) -> int`
Returns the underlying native window handle (`GtkWidget*` on Linux, `NSWindow*` on macOS, `HWND`
on Windows), or `0` if no window has been created.
- Unchecked: `inspects native window pointer on WebViewWindow`

### `webview_detect_os_dark(w: WebViewWindow) -> int`
Detects the host OS dark/light preference on Windows (`RegGetValueA` `AppsUseLightTheme`) and
macOS (`NSUserDefaults` `AppleInterfaceStyle`), returning `1` (dark), `0` (light), or `-1`
(unknown; on Linux prefer `ffi/tray`'s XDG Portal color-scheme detection).
- Returns `result >= -1 and result <= 1`
- Unchecked: `dynamic C FFI OS theme query boundary`

### `webview_enable_hide_on_close(w: WebViewWindow) -> bool`
Connects the window close callback to bounded event-ring slot `WEBVIEW_SLOT_CLOSE` (`0`) so
clicking the window close button queues a close event instead of destroying the window (GTK3
`delete-event` returning `TRUE`, macOS `NSWindowDelegate` `windowShouldClose:` returning `NO`,
Win32 `WM_CLOSE` via slot `15`).
- Unchecked: `dynamic C FFI native event-ring signal registration boundary`

### `webview_enable_action_bridge(w: WebViewWindow) -> bool`
Registers the `pave` WebView-to-Terrane script message handler (`window.webkit.messageHandlers.pave`
on WebKitGTK and macOS `WKWebView`) wired to bounded event-ring slot `WEBVIEW_SLOT_JS_ACTION` (`1`).
- Unchecked: `dynamic C FFI native WebView script-message bridge boundary`

### `webview_read_action(w: WebViewWindow) -> bytes`
Reads the latest `#pave:<action>` token from the live WebView URI (`webkit_web_view_get_uri` on
Linux, `[WKWebView URL].absoluteString` on macOS) without dereferencing transient callback objects.
- Unchecked: `dynamic C FFI WebView URI read boundary`

### `webview_set_title(w: WebViewWindow, title: bytes) -> unit`
Updates the live native window title (`gtk_window_set_title` on Linux, `[NSWindow setTitle:]` on
macOS, `SetWindowTextA` on Windows).
- Given `len(title) <= 256`
- Unchecked: `dynamic C FFI native window title update boundary`

### `webview_focus(w: WebViewWindow) -> unit`
Raises and focuses the native window (`gtk_window_present` on Linux, `makeKeyAndOrderFront:` on
macOS, `SetForegroundWindow` on Windows).
- Unchecked: `dynamic C FFI native window focus boundary`

### `webview_get_size(w: WebViewWindow) -> int`
Queries the current native window width and height packed as `(width << 32) | height`, or returns
`0` if headless or unavailable.
- Returns `result >= 0`
- Unchecked: `dynamic C FFI native window geometry query boundary`

### `webview_open_external_url(w: WebViewWindow, url: bytes) -> bool`
Opens a validated `http://` or `https://` URL in the user's default system browser
(`gtk_show_uri_on_window` on Linux, `NSWorkspace.sharedWorkspace openURL:` on macOS,
`ShellExecuteA("open", url)` on Windows); rejects all non-HTTP(S) schemes.
- Given `len(url) <= 2048`
- Unchecked: `dynamic C FFI default browser open boundary`

### `webview_clipboard_set(w: WebViewWindow, text: bytes) -> bool`
Writes UTF-8 `text` to the native OS clipboard (GTK3 `GtkClipboard`, macOS `NSPasteboard`, or Win32
`CF_TEXT` clipboard).
- Given `len(text) <= 65535`
- Unchecked: `dynamic C FFI native clipboard write boundary`

### `webview_clipboard_get(w: WebViewWindow) -> bytes`
Reads UTF-8 text from the native OS clipboard (up to 64 KiB), or returns `""` when empty or headless.
- Unchecked: `dynamic C FFI native clipboard read boundary`

### `webview_close(w: WebViewWindow) -> unit`
Destroys the native window, clears handles, and unloads non-GLib shared libraries (retaining
WebKitGTK/GTK3 resident on Linux because GLib/GObject libraries register process-global static
GTypes/GQuarks and cannot be safely `dlclose`'d).
- Unchecked: `dynamic C FFI OS WebView teardown boundary`
