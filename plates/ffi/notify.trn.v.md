# ffi/notify

Capability-gated dynamic C FFI binding to native OS desktop notifications (`Only: alloc, ffi`):
- **Linux (`libnotify.so.4`):** FreeDesktop `org.freedesktop.Notifications` via `notify_init`,
  `notify_notification_new`, `notify_notification_set_urgency`, `notify_notification_set_timeout`,
  `notify_notification_show`, and `notify_uninit`
- **macOS (`libobjc.A.dylib` + `Foundation.framework`):** `NSUserNotification` /
  `NSUserNotificationCenter.defaultUserNotificationCenter` via Objective-C runtime `objc_msgSend`
- **Windows (`Shell32.dll` + `User32.dll`):** `Shell_NotifyIconA` balloon toast (`NIF_INFO` in
  `NOTIFYICONDATAA`) with optional `MessageBeep`

## Constants
- `NOTIFY_BACKEND_NONE = 0`
- `NOTIFY_BACKEND_LIBNOTIFY = 1`
- `NOTIFY_BACKEND_MACOS = 2`
- `NOTIFY_BACKEND_WIN32 = 3`
- `NOTIFY_URGENCY_LOW = 0`
- `NOTIFY_URGENCY_NORMAL = 1`
- `NOTIFY_URGENCY_CRITICAL = 2`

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
- `Notifier`: `len(syms) == 12`

## Behavior

### `notify_clamp_urgency(u: int) -> int`
Clamps notification urgency into `0..=2` (`LOW`, `NORMAL`, `CRITICAL`).
- Returns `0 <= result <= 2`

| u | returns |
| --- | --- |
| -1 | 0 |
| 0 | 0 |
| 1 | 1 |
| 2 | 2 |
| 99 | 2 |

### `notify_open_lib(lib_path: bytes, app_name: bytes) -> Notifier`
Loads the host OS notification library (`libnotify.so.4`, `libobjc.A.dylib` + `Foundation.framework`,
or `Shell32.dll` when `lib_path` is empty) and initializes it for `app_name`.
- Given `len(lib_path) <= 4096 and len(app_name) <= 256`
- Unchecked: `dynamic C FFI OS notification boundary`

### `notify_open(app_name: bytes) -> Notifier`
Auto-discovers and initializes the host OS notification backend for `app_name`.
- Given `len(app_name) <= 256`
- Unchecked: `dynamic C FFI OS notification boundary`

### `notify_is_ready(n: Notifier) -> bool`
Returns `true` iff `n` holds an initialized OS notification backend.
- Unchecked: `inspects FFI handle fields on Notifier`

### `notify_backend(n: Notifier) -> int`
Returns `NOTIFY_BACKEND_LIBNOTIFY` (`1`), `NOTIFY_BACKEND_MACOS` (`2`),
`NOTIFY_BACKEND_WIN32` (`3`), or `NOTIFY_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on Notifier`

### `notify_send(n: Notifier, title: bytes, body: bytes, urgency: int, timeout_ms: int) -> bool`
Dispatches a native desktop notification with `title`, `body`, clamped `urgency` (`0..=2`), and
`timeout_ms`. Returns `true` if accepted by the OS notification daemon.
- Given `len(title) <= 255 and len(body) <= 1024`
- Unchecked: `dynamic C FFI OS notification dispatch boundary`

### `notify_close(n: Notifier) -> unit`
Cleans up `libnotify` (`notify_uninit`), clears handle fields, and unloads non-GLib shared library
handles (retaining `libnotify` resident on Linux because GLib/GObject libraries register
process-global static GTypes/GQuarks and cannot be safely `dlclose`'d).
- Unchecked: `dynamic C FFI OS notification teardown boundary`
