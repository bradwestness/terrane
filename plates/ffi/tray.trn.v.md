# ffi/tray

Capability-gated dynamic C FFI binding to native OS system tray / menu bar icons (`Only: alloc, ffi`):
- **Linux (`libayatana-appindicator3.so.1` / `libappindicator3.so.1` / `libgtk-3.so.0`):**
  AppIndicator3 (`app_indicator_new`, `app_indicator_set_status`, `app_indicator_set_label`) or
  GTK3 `GtkStatusIcon` (`gtk_status_icon_new_from_icon_name`, `gtk_status_icon_set_tooltip_text`)
- **macOS (`libobjc.A.dylib` + `AppKit.framework`):** `NSStatusBar.systemStatusBar().statusItemWithLength(-1)`
  + `button.setTitle:` via Objective-C runtime `objc_msgSend`
- **Windows (`Shell32.dll`):** `Shell_NotifyIconA` (`NIM_ADD = 0`, `NIM_MODIFY = 1`, `NIM_DELETE = 2`)
  with `NOTIFYICONDATAA` tooltip text (`NIF_TIP`)

## Constants
- `TRAY_BACKEND_NONE = 0`
- `TRAY_BACKEND_LINUX = 1`
- `TRAY_BACKEND_MACOS = 2`
- `TRAY_BACKEND_WIN32 = 3`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 2 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `TrayIcon`: `len(syms) == 12`

## Behavior

### `tray_truncate_tooltip(text: bytes, max_len: int) -> bytes`
Truncates `text` to at most `max_len` bytes (`0..=255`) for fixed-size OS tooltip buffers such as
Win32 `NOTIFYICONDATAA.szTip[128]`.
- Given `max_len >= 0 and max_len <= 255`
- Returns `len(result) <= max_len and len(result) <= len(text)`

| text | max_len | returns |
| --- | --- | --- |
| "CPU 42%" | 127 | "CPU 42%" |
| "abcdef" | 3 | "abc" |
| "" | 10 | "" |

### `tray_open_lib(lib_path: bytes, icon_id: bytes, tooltip: bytes) -> TrayIcon`
Loads the host OS system tray library (auto-probing Linux Ayatana/GTK3, macOS AppKit, or Windows
`Shell32.dll` when `lib_path` is empty) and prepares a tray/menu-bar handle.
- Given `len(lib_path) <= 4096 and len(icon_id) <= 128 and len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray boundary`

### `tray_open(icon_id: bytes, tooltip: bytes) -> TrayIcon`
Auto-discovers and loads the host OS system tray backend.
- Given `len(icon_id) <= 128 and len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray boundary`

### `tray_is_ready(t: TrayIcon) -> bool`
Returns `true` iff `t` loaded a valid OS system tray backend.
- Unchecked: `inspects FFI handle fields on TrayIcon`

### `tray_backend(t: TrayIcon) -> int`
Returns `TRAY_BACKEND_LINUX` (`1`), `TRAY_BACKEND_MACOS` (`2`), `TRAY_BACKEND_WIN32` (`3`),
or `TRAY_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on TrayIcon`

### `tray_show(t: TrayIcon, tooltip: bytes) -> bool`
Creates and registers the native tray / menu bar item with initial `tooltip` / title text.
- Given `len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray show boundary`

### `tray_set_tooltip(t: TrayIcon, tooltip: bytes) -> bool`
Updates the live tooltip or menu-bar status label (e.g. `"CPU 34% | RAM 61% | 58C"`).
- Given `len(tooltip) <= 127`
- Unchecked: `dynamic C FFI OS tray update boundary`

### `tray_close(t: TrayIcon) -> unit`
Removes the tray / menu bar item, clears handles, and unloads non-GLib shared libraries (retaining
GTK/AppIndicator resident on Linux because GLib/GObject libraries register process-global static
GTypes/GQuarks and cannot be safely `dlclose`'d).
- Unchecked: `dynamic C FFI OS tray close boundary`
