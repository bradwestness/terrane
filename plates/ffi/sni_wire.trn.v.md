# ffi/sni_wire

Pure, Z3-verified D-Bus payload builders (`Only: alloc`, zero `ffi`) for Linux
`org.kde.StatusNotifierItem` (`/StatusNotifierItem`) and `com.canonical.dbusmenu` (`/MenuBar`)
native desktop system-tray protocols.

## Permissions
- Only: `alloc`

## Dependencies
- `ffi/dbus_wire` (allow: `alloc`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max fn params: <= 10
- Overflow: checked

## Behavior

### `sni_get_all_body(id: bytes, title: bytes, icon_name: bytes, tooltip: bytes) -> bytes`
Marshals the complete `a{sv}` property dictionary for `org.kde.StatusNotifierItem`.
- Given `len(id) <= 128 and len(title) <= 255 and len(icon_name) <= 128 and len(tooltip) <= 255`
- Returns `len(result) >= 32`

### `sni_get_prop_body(prop: bytes, id: bytes, title: bytes, icon_name: bytes, tooltip: bytes) -> bytes`
Marshals a single D-Bus variant (`v`) for `org.freedesktop.DBus.Properties.Get` on
`org.kde.StatusNotifierItem`, or `""` if `prop` is unknown.
- Given `len(prop) <= 64 and len(id) <= 128 and len(title) <= 255 and len(icon_name) <= 128 and len(tooltip) <= 255`
- Returns `len(result) >= 0`

| prop | id | title | icon_name | tooltip | returns |
| --- | --- | --- | --- | --- | --- |
| "UnknownProp" | "app" | "App" | "icon" | "tip" | "" |
| "WindowId" | "app" | "App" | "icon" | "tip" | b"\x01i\x00\x00\x00\x00\x00\x00" |

### `sni_menu_get_layout_body() -> bytes`
Marshals the `u(ia{sv}av)` response for `com.canonical.dbusmenu.GetLayout` with native tray items
(`1`: Show / Hide Dashboard, `2`: Export CSV..., `3`: separator, `4`: Quit).
- Returns `len(result) >= 32`

### `sni_menu_get_group_props_body() -> bytes`
Marshals the 8-byte-aligned `a(ia{sv})` response for `com.canonical.dbusmenu.GetGroupProperties`
returning properties for menu items `1..=4` (`Show / Hide Dashboard`, `Export CSV...`, separator,
`Quit`).
- Returns `len(result) >= 32`

### `sni_menu_get_all_body() -> bytes`
Marshals the `a{sv}` property dictionary (`Version`, `TextDirection`, `Status`) for
`com.canonical.dbusmenu`.
- Returns `len(result) >= 32`

### `sni_menu_get_prop_body(prop: bytes) -> bytes`
Marshals a variant (`v`) for `com.canonical.dbusmenu` properties (`Version`, `TextDirection`,
`Status`, `IconThemePath`), or `""` if unknown.
- Given `len(prop) <= 64`
- Returns `len(result) >= 0`

| prop | returns |
| --- | --- |
| "Unknown" | "" |
| "Version" | b"\x01u\x00\x00\x03\x00\x00\x00" |

### `sni_menu_parse_event_click(body: bytes) -> int`
Parses a `com.canonical.dbusmenu.Event(i id, s eventId, v data, u timestamp)` call body and returns
the clicked item `id` (`> 0`) if `eventId == "clicked"`, or `0` otherwise.
- Returns `result >= 0`

| body | returns |
| --- | --- |
| "" | 0 |
| b"\x04\x00\x00\x00\x07\x00\x00\x00clicked\x00" | 4 |

### `sni_introspect_xml() -> bytes`
Returns the D-Bus XML introspection document for `/StatusNotifierItem`.
- Returns `len(result) >= 64`

### `sni_menu_introspect_xml() -> bytes`
Returns the D-Bus XML introspection document for `/MenuBar`.
- Returns `len(result) >= 64`
