# ffi/tray

Capability-gated dynamic C FFI binding to native OS system tray / menu bar icons (`Only: alloc, ffi`):
- **Linux (`org.kde.StatusNotifierItem` + `com.canonical.dbusmenu` over `ffi/dbus`):** Native
  zero-dependency D-Bus tray icon, live tooltip, left-click toggle (`Activate`), right-click menu,
  and live `org.freedesktop.portal.Settings` light/dark theme tracking across GNOME (AppIndicator),
  KDE Plasma, and Waybar; falls back to `libayatana-appindicator3` / `libappindicator3` / `libgtk-3`
  when no `StatusNotifierWatcher` is active
- **macOS (`libobjc.A.dylib` + `AppKit.framework`):** `NSStatusBar.systemStatusBar` +
  `statusItemWithLength:` + `button.title` via Objective-C runtime `objc_msgSend`
- **Windows (`Shell32.dll`):** `Shell_NotifyIconA` (`NIM_ADD` / `NIM_MODIFY` / `NIM_DELETE`)
  filling a 64-bit `NOTIFYICONDATAA` structure

## Constants
- `TRAY_BACKEND_NONE = 0`
- `TRAY_BACKEND_LINUX = 1`
- `TRAY_BACKEND_MACOS = 2`
- `TRAY_BACKEND_WIN32 = 3`
- `TRAY_EVENT_NONE = 0`
- `TRAY_EVENT_ACTIVATE = 1`
- `TRAY_EVENT_MENU_TOGGLE = 2`
- `TRAY_EVENT_MENU_EXPORT = 3`
- `TRAY_EVENT_MENU_QUIT = 4`
- `TRAY_EVENT_THEME_DARK = 5`
- `TRAY_EVENT_THEME_LIGHT = 6`
- `TRAY_EVENT_CUSTOM_ACTION = 7`
- `TRAY_SLOT_ACTIVATE = 2`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)
- `ffi/dbus` (allow: `alloc, ffi`)
- `ffi/dbus_wire` (allow: `alloc`)
- `ffi/sni_wire` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `TrayIcon`: `len(syms) == 16`

## Behavior

### `tray_truncate_tooltip(text: bytes, max_len: int) -> bytes`
Truncates `text` to at most `max_len` (`0..=255`) bytes (e.g., `127` for Win32 `szTip`).
- Given `0 <= max_len <= 255`
- Returns `len(result) <= max_len and len(result) <= len(text)`

| text | max_len | returns |
| --- | --- | --- |
| "CPU 42% \| RAM 61%" | 127 | "CPU 42% \| RAM 61%" |
| "abcdef" | 3 | "abc" |

### `tray_open_lib(lib_path: bytes, icon_id: bytes, tooltip: bytes) -> TrayIcon`
Loads the host OS tray backend (`org.kde.StatusNotifierItem` over session D-Bus or
`libayatana-appindicator3` / `libgtk-3` on Linux, `AppKit` on macOS, `Shell32.dll` on Windows when
`lib_path` is empty) with icon identifier `icon_id` and initial `tooltip`.
- Given `len(lib_path) <= 4096 and len(icon_id) <= 128 and len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray boundary`

### `tray_open(icon_id: bytes, tooltip: bytes) -> TrayIcon`
Auto-discovers and loads the host OS system tray backend.
- Given `len(icon_id) <= 128 and len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray boundary`

### `tray_is_ready(t: TrayIcon) -> bool`
Returns `true` iff `t` loaded a valid OS system tray backend.
- Unchecked: `inspects FFI handle fields on TrayIcon`

### `tray_is_sni(t: TrayIcon) -> bool`
Returns `true` iff `t` is using the native Linux D-Bus `StatusNotifierItem` backend.
- Unchecked: `inspects FFI backend state on TrayIcon`

### `tray_backend(t: TrayIcon) -> int`
Returns `TRAY_BACKEND_LINUX` (`1`), `TRAY_BACKEND_MACOS` (`2`), `TRAY_BACKEND_WIN32` (`3`),
or `TRAY_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on TrayIcon`

### `tray_detected_dark_theme(t: TrayIcon) -> int`
Returns the OS theme detected on startup or via live portal updates: `1` (dark), `0` (light), or
`-1` (unknown / default).
- Unchecked: `inspects live OS theme state detected via D-Bus portal`

### `tray_set_app_info(t: TrayIcon, app_id: bytes, title: bytes) -> unit`
Configures the application identifier and human-readable title reported over D-Bus SNI (`Id` and
`Title` properties).
- Given `len(app_id) <= 128 and len(title) <= 128`
- Unchecked: `mutates app metadata on TrayIcon`

### `tray_attach_window(t: TrayIcon, hwnd: int) -> unit`
Attaches a native window handle (`HWND` on Windows) to `t` so `Shell_NotifyIconA` routes tray click
callbacks to `WM_APP+1` (`0x8001`).
- Unchecked: `stores native window handle on TrayIcon`

### `tray_set_menu_spec(t: TrayIcon, spec: bytes) -> unit`
Configures dynamic custom tray menu items as newline-separated `"Label|action"` lines (`"---"` for
a separator, `"__toggle"` for show/hide, `"__quit"` for quit, or any custom action token returned
via `TRAY_EVENT_CUSTOM_ACTION` + `tray_last_menu_action`). Emits D-Bus `LayoutUpdated` when active.
- Given `len(spec) <= 4096`
- Unchecked: `stores custom menu spec on TrayIcon and notifies D-Bus menu host`

### `tray_last_menu_action(t: TrayIcon) -> bytes`
Returns the most recent custom tray menu action token dispatched by `tray_poll_event`.
- Unchecked: `inspects TrayIcon last_menu_action field`

### `tray_show(t: TrayIcon, tooltip: bytes) -> bool`
Creates and registers the native tray / menu bar item with initial `tooltip` / title text.
- Given `len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray show boundary`

### `tray_set_tooltip(t: TrayIcon, tooltip: bytes) -> bool`
Updates the live tooltip or menu-bar status label (e.g. `"CPU 34% | RAM 61% | 58C"`).
- Given `len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray update boundary`

### `tray_poll_event(t: TrayIcon) -> int`
Non-blockingly pumps incoming tray/menu/theme D-Bus requests (answering SNI/DBusMenu queries
automatically) and returns the next `TRAY_EVENT_*` code (`0..=7`).
- Unchecked: `dynamic C FFI D-Bus tray/menu/theme event pump`

### `tray_close(t: TrayIcon) -> unit`
Removes the tray / menu bar item, closes D-Bus connections, clears handles, and unloads non-GLib
shared libraries (retaining GTK/AppIndicator resident on Linux because GLib/GObject libraries
register process-global static GTypes/GQuarks and cannot be safely `dlclose`'d).
- Unchecked: `dynamic C FFI OS tray close boundary`
