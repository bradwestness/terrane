# ffi/pave_mobile/device

Pure (`Only: alloc`) Pave Mobile device control commands and state-event decoders for orientation
locking, rotation notifications, keep-screen-awake, flashlight torch, clipboard write, and network
connectivity events.

## Constants
- `ORIENT_AUTO = 0`
- `ORIENT_PORTRAIT = 1`
- `ORIENT_LANDSCAPE = 2`
- `ORIENT_LANDSCAPE_RIGHT = 3`
- `ORIENT_PORTRAIT_UPSIDE_DOWN = 4`
- `CONN_OFFLINE = 0`
- `CONN_WIFI = 1`
- `CONN_CELLULAR = 2`
- `CONN_OTHER = 3`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `device_lock_orientation(app: ffi/pave_mobile/app::MobileApp, mode: int) -> bool`
Queues `CMD_LOCK_ORIENTATION` (`ORIENT_AUTO`, `ORIENT_PORTRAIT`, or `ORIENT_LANDSCAPE`); rejects
out-of-range modes without mutating `app`.
- Returns `result == (old(app.cmd_count) < 256 and 0 <= mode <= 2) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `device_keep_awake(app: ffi/pave_mobile/app::MobileApp, on: bool) -> bool`
Queues `CMD_KEEP_AWAKE` to toggle Android `FLAG_KEEP_SCREEN_ON` / iOS `isIdleTimerDisabled`.
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `device_set_torch(app: ffi/pave_mobile/app::MobileApp, on: bool) -> bool`
Queues `CMD_TORCH` to toggle the device camera flash torch (requires `Device: torch` or `camera`).
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `device_clipboard_set(app: ffi/pave_mobile/app::MobileApp, text: bytes) -> bool`
Queues `CMD_CLIPBOARD_SET` to copy UTF-8 `text` into the mobile OS clipboard.
- Given `len(text) <= 8192`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `device_event_orientation(ev: ffi/pave_mobile/app::MobileEvent) -> int`
Decodes the orientation constant (`ORIENT_PORTRAIT..ORIENT_PORTRAIT_UPSIDE_DOWN`, or `ORIENT_AUTO`
if not an orientation event) from a `MOBILE_EVENT_ORIENTATION` event.
- Returns `0 <= result <= 4`
- Unchecked: `inspects 1-byte orientation code in MobileEvent payload`

### `device_event_connectivity(ev: ffi/pave_mobile/app::MobileEvent) -> int`
Decodes the network connectivity state (`CONN_OFFLINE..CONN_OTHER`) from a
`MOBILE_EVENT_CONNECTIVITY` event.
- Returns `0 <= result <= 3`
- Unchecked: `inspects 1-byte connectivity code in MobileEvent payload`

### `device_orientation_label(orient: int) -> bytes`
Returns a human-readable orientation label (`"Portrait"`, `"Landscape"`, `"Auto"`).
- Returns `len(result) >= 4`

| orient | returns |
| --- | --- |
| 1 | "Portrait" |
| 2 | "Landscape" |
| 3 | "Landscape" |
| 0 | "Auto" |

### `device_connectivity_label(conn: int) -> bytes`
Returns a human-readable connectivity label (`"Offline"`, `"Wi-Fi"`, `"Cellular"`, `"Online"`).
- Returns `len(result) >= 5`

| conn | returns |
| --- | --- |
| 0 | "Offline" |
| 1 | "Wi-Fi" |
| 2 | "Cellular" |
| 3 | "Online" |
