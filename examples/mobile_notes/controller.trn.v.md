# mobile_notes/controller

Pure (`Only: alloc`) Pave Mobile view-controller connecting `mobile_notes/core`, compile-time
`views/*.html` templates, and `ffi/pave_mobile/app` TLV commands with zero I/O or FFI permissions.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/pave` (allow: `alloc`)
- `ffi/pave_mobile` (allow: `alloc`)

## Limits
- Wasm size: <= 80 KB
- Memory: <= 2 MB
- Fuel: <= 3,000,000
- Overflow: checked

## Behavior

### `render_notes_list(store: mobile_notes/core::NoteStore) -> bytes`
Renders all notes through compiled `views/partials/note_item.html` and `views/partials/notes_list.html`.
- Returns `len(result) >= 8`
- Unchecked: `composes compiled HTML partial fragments from NoteStore`

### `render_device_panel(dev_state: mobile_notes/core::DeviceState) -> bytes`
Renders the mobile device capability panel through compiled `views/partials/device_panel.html`.
- Returns `len(result) >= 8`
- Unchecked: `composes compiled device_panel partial HTML from DeviceState`

### `handle_mobile_event(app: ffi/pave_mobile/app::MobileApp, store: mobile_notes/core::NoteStore, dev_state: mobile_notes/core::DeviceState, ev: ffi/pave_mobile/app::MobileEvent) -> unit`
Processes a decoded `MobileEvent` (`INIT`, `ACTION`, `THEME_*`, `ORIENTATION`, `CONNECTIVITY`,
`SENSOR`, `LOCATION`, `MEDIA_RESULT`, `PERM_DENIED`), updates `NoteStore`/`DeviceState`, and queues
the resulting `MobileApp` TLV commands (`LOAD_HTML`, partial `swap`, `set_text`, `sync_theme`,
`haptic`, `share`, `open_url`, `secure_set`, `sensor_start`/`stop`, `location_once`, `camera_capture`).
- Unchecked: `dispatches MobileEvent variants into NoteStore, DeviceState, and MobileApp TLV commands`
