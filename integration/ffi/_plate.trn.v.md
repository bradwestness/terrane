# integration/ffi

Real-library & real-daemon integration suites exercising Terrane's quarantined C FFI bindings
(`plates/ffi/*`) against genuine upstream shared libraries and OS daemons (not mock C shims):
- `integration/ffi/embedded_db` — Real `libsqlite3`/`winsqlite3.dll`, `liblmdb`, `libduckdb`, and `librocksdb`
- `integration/ffi/odbc` — Real `unixODBC` (`libodbc.so.2`) + SQLite/PostgreSQL ODBC driver
- `integration/ffi/krb5` — Real MIT Kerberos KDC (`krb5kdc`) + real `libgssapi_krb5.so.2` / `GSS.framework` AP-REQ & SPNEGO verification
- `integration/ffi/desktop` — Real Linux desktop stack under `xvfb-run` + `dbus-run-session` (`WebKitGTK`, `GTK3`, `libnotify`, `libsecret-1`, `procfs`/`sysfs`)

Kept outside `plates/**/tests/` so `terrane test plates` remains offline and deterministic; run
locally via `./integration/ffi/run-container.sh <suite>` or via `.github/workflows/ffi-integration.yml`.

## Permissions
- Only: `alloc, clock, fs, io, ffi`

## Dependencies
- `std` (allow: `alloc, clock, fs, io`)
- `ffi` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 512 KB
- Max fn params: <= 10
- Max fn branches: <= 50
- Max file lines: <= 500
- Overflow: checked
