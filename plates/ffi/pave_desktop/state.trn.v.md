# ffi/pave_desktop/state

Pure `ffi`-free (`Only: alloc, io, fs`) cross-platform desktop state helpers for **Pave Desktop**:
- Persistent window geometry (`window.json` in `PAVE_DATA_DIR` via `ext/pave/storage`)
- OS autostart-at-login entry management (Linux XDG `~/.config/autostart/*.desktop`, macOS
  `~/Library/LaunchAgents/*.plist`, Windows Startup `.cmd`)
- Cross-platform `SingleInstance` lock file + atomic URI/file-open forwarding inbox

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `ext/pave` (allow: `alloc, io, fs`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Overflow: checked

## Behavior

### `geometry_new(width: int, height: int, x: int, y: int) -> WindowGeometry`
Constructs a valid `WindowGeometry` with `width` and `height` clamped to `240..=3840`.
- Returns `result.valid and 240 <= result.width <= 3840 and 240 <= result.height <= 3840`

### `geometry_encode_json(g: WindowGeometry) -> bytes`
Serializes `g` into compact canonical JSON (`{"w":<w>,"h":<h>,"x":<x>,"y":<y>}`).
- Returns `16 <= len(result) <= 256`

### `geometry_decode_json(raw: bytes) -> WindowGeometry`
Parses `window.json` content into `WindowGeometry`, clamping `width` and `height` to `240..=3840`
(returning `valid = false` if malformed or missing `w`/`h`).
- Given `len(raw) <= 4096`
- Returns `not result.valid or (240 <= result.width <= 3840 and 240 <= result.height <= 3840)`

### `geometry_save_dir(dir: bytes, g: WindowGeometry) -> bool`
Atomically writes `<dir>/window.json` via `std/fs/file::write_atomic`.
- Given `len(dir) >= 1 and len(dir) <= 1024`
- Unchecked: `writes window.json atomically to host filesystem`

### `geometry_load_dir(dir: bytes) -> WindowGeometry`
Reads and parses `<dir>/window.json`, returning `valid = false` when absent or corrupt.
- Given `len(dir) >= 1 and len(dir) <= 1024`
- Unchecked: `reads window.json from host filesystem`

### `geometry_save(app_id: bytes, g: WindowGeometry) -> bool`
Resolves `ext/pave/storage::ensure_app_data_dir(app_id)` and atomically saves `window.json`.
- Given `len(app_id) <= 128`
- Unchecked: `saves window.json in PAVE_DATA_DIR`

### `geometry_load(app_id: bytes) -> WindowGeometry`
Resolves `ext/pave/storage::app_data_dir(app_id)` and loads `window.json` if present.
- Given `len(app_id) <= 128`
- Unchecked: `loads window.json from PAVE_DATA_DIR`

### `autostart_desktop_entry(app_id: bytes, name: bytes, exec_path: bytes) -> bytes`
Generates a sanitized XDG `.desktop` autostart entry (stripping CR/LF from fields).
- Given `len(app_id) <= 128 and len(name) <= 128 and len(exec_path) <= 1024`
- Returns `len(result) >= 48`

### `autostart_macos_plist(app_id: bytes, exec_path: bytes) -> bytes`
Generates an XML-escaped macOS `LaunchAgents` `.plist` autostart manifest.
- Given `len(app_id) <= 128 and len(exec_path) <= 1024`
- Returns `len(result) >= 64`

### `autostart_set_in_dir(dir: bytes, app_id: bytes, name: bytes, exec_path: bytes, enabled: bool) -> bool`
Writes (`enabled = true`) or removes (`enabled = false`) `<dir>/<slug>.desktop` inside `dir`.
- Given `len(dir) >= 1 and len(dir) <= 1024 and len(app_id) <= 128 and len(name) <= 128 and len(exec_path) <= 1024`
- Unchecked: `writes or removes autostart manifest file on host filesystem`

### `autostart_set(app_id: bytes, name: bytes, exec_path: bytes, enabled: bool) -> bool`
Enables or disables OS login autostart for `app_id` in the host OS autostart location
(Linux XDG `~/.config/autostart/*.desktop`, macOS `~/Library/LaunchAgents/*.plist`, or Windows
Startup `.cmd`).
- Given `len(app_id) <= 128 and len(name) <= 128 and len(exec_path) <= 1024`
- Unchecked: `writes or removes OS autostart manifest on host filesystem`

### `single_instance_acquire_dir(dir: bytes, app_id: bytes, open_uri: bytes) -> SingleInstance`
Acquires single-instance primary ownership for `app_id` inside `dir`. If a primary lock already
exists, atomically forwards `open_uri` (when non-empty) to `<dir>/<slug>.inbox` and returns
`is_primary = false`. Otherwise creates `<dir>/<slug>.lock` and returns `is_primary = true`.
- Given `len(dir) >= 1 and len(dir) <= 1024 and len(app_id) <= 128 and len(open_uri) <= 2048`
- Unchecked: `coordinates SingleInstance lock and inbox files on host filesystem`

### `single_instance_acquire(app_id: bytes, open_uri: bytes) -> SingleInstance`
Acquires single-instance ownership inside `ext/pave/storage::ensure_app_data_dir(app_id)`.
- Given `len(app_id) <= 128 and len(open_uri) <= 2048`
- Unchecked: `coordinates SingleInstance lock in PAVE_DATA_DIR`

### `single_instance_poll_uri(si: SingleInstance) -> bytes`
Consumes any initial launch URI or newly forwarded URI from `<slug>.inbox` (clearing the inbox
file once read), or returns `""` when none is pending.
- Unchecked: `reads and clears SingleInstance URI inbox file on host filesystem`

### `single_instance_release(si: SingleInstance) -> unit`
Removes the primary `<slug>.lock` file when the primary instance exits cleanly.
- Unchecked: `removes SingleInstance lock file on host filesystem`
