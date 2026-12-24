# Real-Library FFI Integration Suites (`integration/ffi`)

Zero-mock integration suites exercising Terrane's quarantined C FFI bindings (`plates/ffi/*`)
against genuine upstream shared libraries and OS daemons inside ephemeral `podman`/`docker`
containers (and live on macOS/Windows runners via `.github/workflows/ffi-integration.yml`):

| Suite | Real Libraries & Daemons Verified |
| --- | --- |
| `embedded_db` | Real `libsqlite3.so` / `winsqlite3.dll`, `liblmdb.so` (ACID commit & abort), official `libduckdb.so` (`v1.2.1`, `$1` CEL query + `f64`), and `librocksdb.so` (7-arg put / 6-arg get / 5-arg delete) |
| `odbc` | Real `unixODBC` (`libodbc.so.2`) + `libsqliteodbc` (8-arg `SQLDriverConnect`, 10-arg `SQLBindParameter` via `odbc_query_cel`) |
| `krb5` | Real MIT Kerberos KDC (`krb5kdc` realm `TERRANE.TEST`), `kinit` TGT, real 13-arg `libgssapi_krb5.so.2` minting both raw KRB5 AP-REQ and RFC 4178 SPNEGO tokens cryptographically verified via `gss_accept_sec_context` |
| `desktop` | Real headless Linux desktop under `xvfb-run` + `dbus-run-session`: live delta CPU% telemetry, real `WebKitGTK 4.1` window + HTML load + GTK event pump, real `GTK3` tray, real `libnotify` over D-Bus (`org.freedesktop.Notifications`), real `gnome-keyring-daemon` + `libsecret-1` secret roundtrip, and `examples/host_telemetry --desktop --max-ticks 2` |

## Running Locally

```bash
# Run a single suite (auto-detects podman or docker)
./integration/ffi/run-container.sh embedded_db
./integration/ffi/run-container.sh odbc
./integration/ffi/run-container.sh krb5
./integration/ffi/run-container.sh desktop

# Run all four suites
./integration/ffi/run-container.sh all
```
