# integration/ffi/desktop/main

Real Linux desktop integration suite exercising `ffi/telemetry`, `ffi/webview` (`WebKitGTK`),
`ffi/tray` (`GTK3`), `ffi/notify` (`libnotify`), and `ffi/keychain` (`libsecret-1`) against real
OS shared libraries under `xvfb-run` + `dbus-run-session`.

## Permissions
- Only: `alloc, clock, fs, io, ffi`

## Dependencies
- `std/core` (allow: `pure`)
- `std/time` (allow: `clock`)
- `ffi/telemetry` (allow: `alloc, ffi`)
- `ffi/webview` (allow: `alloc, ffi`)
- `ffi/tray` (allow: `alloc, ffi`)
- `ffi/notify` (allow: `alloc, ffi`)
- `ffi/keychain` (allow: `alloc, ffi`)

## Behavior

### `main() -> int`
Runs live desktop verification against real `WebKitGTK`, `GTK3`, `libnotify`, `libsecret-1`, and
`libc` procfs/sysfs telemetry (verifying live delta CPU%, real WebView HTML load & GTK event pump,
real D-Bus notification delivery, and real Secret Service keychain roundtrip when unlocked).
- Unchecked: `live headless Linux desktop FFI integration suite`
