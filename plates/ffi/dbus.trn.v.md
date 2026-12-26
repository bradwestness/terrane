# ffi/dbus

Capability-gated Linux session D-Bus 1.0 client (`Only: alloc, ffi`) over `AF_UNIX` via `libc`
(`socket`, `connect`, `send`, `recv`, `poll`, `close`, `getenv`, `getuid`), using the Z3-verified
`ffi/dbus_wire` codec. Powers zero-dependency `org.kde.StatusNotifierItem` + `com.canonical.dbusmenu`
tray icons and live `org.freedesktop.portal.Settings` light/dark theme sync with zero extra `.so`
dependencies.

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)
- `ffi/dbus_wire` (allow: `alloc`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `DbusConn`: `len(syms) == 10`

## Behavior

### `dbus_extract_unix_path(addr: bytes) -> bytes`
Extracts the filesystem socket path from a `DBUS_SESSION_BUS_ADDRESS` string (e.g.,
`"unix:path=/run/user/1000/bus,guid=..."` -> `"/run/user/1000/bus"`), returning `""` if absent.
- Given `len(addr) <= 4096`
- Returns `len(result) <= len(addr)`

| addr | returns |
| --- | --- |
| "unix:path=/run/user/1000/bus" | "/run/user/1000/bus" |
| "unix:path=/tmp/d.sock,guid=abc" | "/tmp/d.sock" |
| "tcp:host=127.0.0.1" | "" |

### `dbus_connect_session() -> DbusConn`
Connects to the Linux user session D-Bus (`$DBUS_SESSION_BUS_ADDRESS` or `$XDG_RUNTIME_DIR/bus`),
completes `EXTERNAL` SASL authentication, and calls `org.freedesktop.DBus.Hello`.
- Unchecked: `dynamic C FFI libc AF_UNIX session D-Bus boundary`

### `dbus_is_connected(c: DbusConn) -> bool`
Returns `true` iff `c` holds an authenticated session D-Bus socket.
- Unchecked: `inspects FFI connection state`

### `dbus_next_serial(c: DbusConn) -> int`
Allocates and returns the next non-zero D-Bus message serial (`1..=2147483647`).
- Returns `result >= 1 and result <= 2147483647`

### `dbus_send(c: DbusConn, msg: bytes) -> bool`
Writes a framed D-Bus message onto the session socket.
- Given `len(msg) <= 131072`
- Unchecked: `dynamic C FFI libc socket send boundary`

### `dbus_poll_next_msg(c: DbusConn, timeout_ms: int) -> bytes`
Reads and returns the next complete framed D-Bus message (waiting at most `timeout_ms` ms), or
`""` if none is available yet.
- Given `timeout_ms >= 0 and timeout_ms <= 5000`
- Unchecked: `dynamic C FFI libc socket poll/recv boundary`

### `dbus_query_portal_color_scheme(c: DbusConn) -> int`
Subscribes to `org.freedesktop.portal.Settings.SettingChanged` and queries
`org.freedesktop.appearance` / `color-scheme`, returning `DBUS_COLOR_DARK` (`1`),
`DBUS_COLOR_LIGHT` (`2`), `DBUS_COLOR_DEFAULT` (`0`), or `DBUS_COLOR_UNKNOWN` (`-1`).
- Unchecked: `dynamic C FFI D-Bus XDG Portal theme query`

### `dbus_register_sni(c: DbusConn, obj_path: bytes) -> bool`
Checks that `org.kde.StatusNotifierWatcher` has an active owner on the session bus via
`org.freedesktop.DBus.NameHasOwner`, then sends `RegisterStatusNotifierItem(obj_path)` without
draining subsequent messages so immediate `Properties.GetAll` / `Introspect` callbacks from the
watcher are preserved for `tray_poll_event`.
- Given `len(obj_path) <= 255`
- Unchecked: `dynamic C FFI D-Bus StatusNotifierWatcher registration`

### `dbus_close(c: DbusConn) -> unit`
Closes the session D-Bus file descriptor cleanly.
- Unchecked: `dynamic C FFI libc socket close boundary`
