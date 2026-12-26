# ffi/dialog

Capability-gated dynamic C FFI binding to native OS file save/open dialogs and alert boxes
(`Only: alloc, ffi`):
- **Linux (`libgtk-3.so.0`):** `gtk_init_check`, `gtk_file_chooser_dialog_new`
  (`GTK_FILE_CHOOSER_ACTION_SAVE` / `OPEN`), `gtk_file_chooser_set_current_name`, `gtk_dialog_run`,
  `gtk_file_chooser_get_filename`, `gtk_message_dialog_new`, `gtk_widget_destroy`, `g_free`
- **Windows (`Comdlg32.dll` + `User32.dll`):** `GetSaveFileNameA` / `GetOpenFileNameA`
  (`OPENFILENAMEA` 152-byte struct) and `MessageBoxA`
- **macOS (`libobjc.A.dylib` + `AppKit.framework`):** `NSSavePanel`, `NSOpenPanel`, and `NSAlert`
  via Objective-C runtime `objc_msgSend`

## Constants
- `DIALOG_BACKEND_NONE = 0`
- `DIALOG_BACKEND_GTK3 = 1`
- `DIALOG_BACKEND_MACOS = 2`
- `DIALOG_BACKEND_WIN32 = 3`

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
- `DialogHost`: `len(syms) == 14`

## Behavior

### `dialog_win32_filter(label: bytes, pattern: bytes) -> bytes`
Builds a double-NUL-terminated Win32 `OPENFILENAMEA.lpstrFilter` buffer (`"<label>\0<pattern>\0\0"`).
- Given `len(label) <= 128 and len(pattern) <= 128`
- Returns `len(result) == len(label) + len(pattern) + 3`

| label | pattern | returns |
| --- | --- | --- |
| "SVG" | "*.svg" | b"SVG\x00*.svg\x00\x00" |
| "CSV" | "*.csv" | b"CSV\x00*.csv\x00\x00" |

### `dialog_open_lib(lib_path: bytes) -> DialogHost`
Loads the host OS dialog library (`libgtk-3.so.0`, `libobjc.A.dylib` + `AppKit.framework`, or
`Comdlg32.dll` + `User32.dll` when `lib_path` is empty).
- Given `len(lib_path) <= 4096`
- Unchecked: `dynamic C FFI OS dialog boundary`

### `dialog_open() -> DialogHost`
Auto-discovers and loads the host OS dialog backend.
- Unchecked: `dynamic C FFI OS dialog boundary`

### `dialog_is_ready(d: DialogHost) -> bool`
Returns `true` iff `d` loaded a valid OS dialog library.
- Unchecked: `inspects FFI handle fields on DialogHost`

### `dialog_backend(d: DialogHost) -> int`
Returns `DIALOG_BACKEND_GTK3` (`1`), `DIALOG_BACKEND_MACOS` (`2`), `DIALOG_BACKEND_WIN32` (`3`),
or `DIALOG_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on DialogHost`

### `dialog_save_file(d: DialogHost, title: bytes, default_name: bytes) -> bytes`
Displays a native OS Save File dialog pre-populated with `default_name`, returning the chosen path
or `""` if cancelled or headless.
- Given `len(title) <= 256 and len(default_name) <= 256`
- Unchecked: `dynamic C FFI OS Save File dialog boundary`

### `dialog_open_file(d: DialogHost, title: bytes) -> bytes`
Displays a native OS Open File dialog, returning the chosen path or `""` if cancelled or headless.
- Given `len(title) <= 256`
- Unchecked: `dynamic C FFI OS Open File dialog boundary`

### `dialog_alert(d: DialogHost, title: bytes, message: bytes) -> bool`
Displays a native OS informational alert dialog, returning `true` when dismissed cleanly.
- Given `len(title) <= 256 and len(message) <= 1024`
- Unchecked: `dynamic C FFI OS alert dialog boundary`

### `dialog_close(d: DialogHost) -> unit`
Clears the OS dialog handles and unloads non-GLib shared libraries (retaining GTK3 resident on
Linux because GLib/GObject libraries register process-global static GTypes/GQuarks and cannot be
safely `dlclose`'d).
- Unchecked: `dynamic C FFI OS dialog close boundary`
