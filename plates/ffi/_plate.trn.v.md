# ffi

Quarantined, opt-in capability-gated dynamic C FFI plate (`Only: alloc, ffi`) providing P/Invoke-style
runtime shared-library loading (`dlopen`/`dlsym`/`dlclose` on Linux & macOS,
`LoadLibraryA`/`GetProcAddress`/`FreeLibrary` on Windows), typed C ABI call wrappers (`ffi/cabi`,
supporting 0..16 integer/pointer arguments and IEEE-754 `f64` calls), and native C library bindings:
- `ffi/cabi` — core dynamic loader, 0..16-arg call wrappers, C-string & struct field marshaling
- `ffi/sqlite` — system `libsqlite3` binding with schema-checked CEL `WHERE` queries
- `ffi/duckdb` — embedded analytical `libduckdb` binding with prepared & CEL `WHERE` queries
- `ffi/lmdb` — memory-mapped transactional `liblmdb` KV binding
- `ffi/rocksdb` — embedded LSM-tree `librocksdb` KV binding
- `ffi/odbc` — universal SQL bridge (`unixODBC` / `iODBC` / Windows `odbc32.dll`) with CEL `WHERE`
- `ffi/oracle` — Oracle Database native client (`ODPI-C` `libodpic`) with CEL `WHERE`
- `ffi/krb5` — OS Kerberos/SPNEGO token exchange (`libgssapi_krb5`, macOS `GSS.framework`, Windows `Secur32.dll` SSPI)
- `ffi/keychain` — OS secret storage (`libsecret-1`, macOS `Security.framework`, Windows `Crypt32.dll` DPAPI)
- `ffi/notify` — OS desktop notifications (`libnotify`, macOS `NSUserNotification`, Windows `Shell_NotifyIconA`)
- `ffi/dialog` — OS Save/Open file & alert dialogs (`GTK3`, macOS `AppKit`, Windows `Comdlg32`/`User32`)
- `ffi/tray` — OS system tray / menu bar (Linux D-Bus `StatusNotifierItem` + `DBusMenu` / `AppIndicator3` / `GTK3`, macOS `NSStatusBar`, Windows `Shell_NotifyIconA`)
- `ffi/dbus_wire` — pure Z3-verified D-Bus 1.0 little-endian wire codec & XDG Portal theme parser (`Only: alloc`)
- `ffi/sni_wire` — pure Z3-verified `org.kde.StatusNotifierItem` & `com.canonical.dbusmenu` payload builders (`Only: alloc`)
- `ffi/dbus` — Linux session D-Bus 1.0 transport over `AF_UNIX` via `libc`
- `ffi/webview` — OS system WebView (`WebKitGTK` with dark chrome & JS eval, macOS `WKWebView`, Windows WebView2/Edge app shell)
- `ffi/telemetry` — Cross-platform host CPU/RAM/GPU/thermal telemetry (`libc` procfs/sysfs, macOS `sysctl`, Win32 `Kernel32`)
- `ffi/pave_desktop` — Pave Desktop controller runtime (`ffi/pave_desktop/app`) and persistent desktop state (`ffi/pave_desktop/state`: `window.json` geometry, OS autostart-at-login, `SingleInstance` lock + URI forwarding) composing `ext/pave/{webview,storage}` with `ffi/{webview,tray,notify,dialog,keychain,cabi}`
- `ffi/pave_mobile` — Pave Mobile controller runtime (`ffi/pave_mobile/app`) with Z3-verified TLV command-buffer protocol, Base64 line framing, `ext/pave/webview` partial swaps, haptics, share, notifications, safe URL opening, status bar, secure storage, and biometric prompts for Android & iOS WebView shells

Keeping C FFI quarantined under `plates/ffi/` ensures `plates/std/` and `plates/ext/` remain
mechanically incapable of invoking `ffi.*` intrinsics; consumers must explicitly opt into `ffi` in
both their own `## Permissions` and dependency `allow:` clauses, and every spec using `ffi` is flagged
as an unverified TCB boundary in VerifiedMark reports.

## Permissions
- Only: `alloc, io, clock, fs, ffi`

## Includes
- `ffi/pave_desktop`
- `ffi/pave_mobile`

## Limits
- Wasm size: <= 192 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Overflow: checked

## Guidance
- Every `ffi/*` module requires explicit `Only: alloc, ffi` — never grant `ffi` to business-logic plates that do not load native shared libraries.
- Prefer pure-Terrane `ext/*` drivers (`ext/sqlite`, `ext/postgres`, `ext/tls`) when zero-dependency portability is the priority; use `ffi/*` when you specifically need system/enterprise C libraries (DuckDB, LMDB, RocksDB, ODBC, Oracle OCI, Kerberos/SPNEGO, OS Keychain, native WebView/Tray/Dialog/Notify/Telemetry).
- Every `ffi/*` module exposes both auto-discovery `*_open(...)` and explicit `*_open_lib(lib_path, ...)` for pinned paths or hermetic tests; always pair open handles with their matching `*_close` / `*_destroy_*` / `*_release` call and keep long-lived handles outside `(arena_scope ...)`.
