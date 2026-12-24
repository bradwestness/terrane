# ffi/krb5

Capability-gated dynamic C FFI binding to OS Kerberos / SPNEGO authentication libraries for
Active Directory & Integrated Windows Auth (IWA) across all three desktop/server OS families:
- **Linux (`libgssapi_krb5.so.2`) & macOS (`/System/Library/Frameworks/GSS.framework/GSS`):**
  MIT/Heimdal GSSAPI (`gss_import_name`, 13-argument `gss_init_sec_context` with SPNEGO or Kerberos 5
  OID, `gss_release_buffer`, `gss_release_name`, `gss_delete_sec_context`, `gss_display_status`)
- **Windows (`Secur32.dll`):** Native SSPI (`9`-argument `AcquireCredentialsHandleA` for `"Negotiate"`
  or `"Kerberos"`, `12`-argument `InitializeSecurityContextA`, `FreeCredentialsHandle`,
  `DeleteSecurityContext`)

Produces raw SPNEGO/Kerberos binary tokens ready for `ext/mssql` (`SSPI`), `ext/postgres` (`GSSAPI`),
and `ext/kafka` (`SASL GSSAPI`).

## Constants
- `KRB5_BACKEND_NONE = 0`
- `KRB5_BACKEND_GSSAPI = 1`
- `KRB5_BACKEND_SSPI = 2`
- `GSS_S_COMPLETE = 0`
- `GSS_S_CONTINUE_NEEDED = 1`
- `SEC_E_OK = 0`
- `SEC_I_CONTINUE_NEEDED = 590610`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `Krb5Ctx`: `len(syms) == 10`

## Behavior

### `krb5_build_spn(service: bytes, host: bytes, port: int, windows_style: bool) -> bytes`
Formats a Kerberos Service Principal Name (SPN): `"service/host[:port]"` when `windows_style` is
`true` (SSPI / Active Directory `MSSQLSvc/db.corp.local:1433`) or `"service@host"` when `false`
(POSIX GSSAPI hostbased service `postgres@db.corp.local` / `kafka@broker.corp.local`). Returns `""`
if `service` or `host` is empty.
- Given `len(service) <= 128 and len(host) <= 512 and port >= 0 and port <= 65535`
- Returns `len(result) >= 0`

| service | host | port | windows_style | returns |
| --- | --- | --- | --- | --- |
| "MSSQLSvc" | "sql01.corp.local" | 1433 | true | "MSSQLSvc/sql01.corp.local:1433" |
| "MSSQLSvc" | "sql01.corp.local" | 0 | true | "MSSQLSvc/sql01.corp.local" |
| "postgres" | "pg01.corp.local" | 5432 | false | "postgres@pg01.corp.local" |
| "" | "pg01.corp.local" | 0 | false | "" |

### `krb5_oid_spnego() -> bytes`
Returns the DER-encoded SPNEGO mechanism OID (`1.3.6.1.5.5.2`, 6 bytes).
- Returns `len(result) == 6`

| returns |
| --- |
| b"\x2b\x06\x01\x05\x05\x02" |

### `krb5_oid_kerberos5() -> bytes`
Returns the DER-encoded Kerberos v5 mechanism OID (`1.2.840.113554.1.2.2`, 9 bytes).
- Returns `len(result) == 9`

| returns |
| --- |
| b"\x2a\x86\x48\x86\xf7\x12\x01\x02\x02" |

### `krb5_oid_hostbased_service() -> bytes`
Returns the DER-encoded `GSS_C_NT_HOSTBASED_SERVICE` name-type OID (`1.2.840.113554.1.2.1.4`, 10 bytes).
- Returns `len(result) == 10`

| returns |
| --- |
| b"\x2a\x86\x48\x86\xf7\x12\x01\x02\x01\x04" |

### `krb5_open_lib(lib_path: bytes) -> Krb5Ctx`
Loads the OS Kerberos library (`libgssapi_krb5.so.2`, `/System/Library/Frameworks/GSS.framework/GSS`,
or `Secur32.dll` when `lib_path` is empty) and detects whether GSSAPI (`KRB5_BACKEND_GSSAPI = 1`)
or Windows SSPI (`KRB5_BACKEND_SSPI = 2`) symbols are available.
- Given `len(lib_path) <= 4096`
- Unchecked: `dynamic C FFI OS Kerberos/GSSAPI/SSPI boundary`

### `krb5_open() -> Krb5Ctx`
Auto-discovers and loads the host OS Kerberos library (MIT GSSAPI on Linux, GSS.framework on macOS,
or Secur32.dll SSPI on Windows).
- Unchecked: `dynamic C FFI OS Kerberos/GSSAPI/SSPI boundary`

### `krb5_is_ready(k: Krb5Ctx) -> bool`
Returns `true` iff `k` loaded a valid GSSAPI or SSPI backend.
- Unchecked: `inspects FFI handle fields on Krb5Ctx`

### `krb5_backend(k: Krb5Ctx) -> int`
Returns `KRB5_BACKEND_GSSAPI` (`1`), `KRB5_BACKEND_SSPI` (`2`), or `KRB5_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on Krb5Ctx`

### `krb5_step(k: Krb5Ctx, spn: bytes, use_spnego: bool, server_token: bytes) -> Krb5Step`
Executes one client security-context negotiation round for target `spn` (using SPNEGO when
`use_spnego` is `true` or raw Kerberos 5 when `false`), feeding optional `server_token` from the
previous challenge and returning `Krb5Step { ok, complete, status, token, err_msg }`.
- Given `len(spn) <= 512 and len(server_token) <= 65536`
- Unchecked: `dynamic C FFI OS Kerberos/GSSAPI/SSPI boundary`

### `krb5_close(k: Krb5Ctx) -> unit`
Releases any active GSSAPI/SSPI security context, imported target name, and credentials handle,
and unloads the OS Kerberos library.
- Unchecked: `dynamic C FFI OS Kerberos/GSSAPI/SSPI boundary`
