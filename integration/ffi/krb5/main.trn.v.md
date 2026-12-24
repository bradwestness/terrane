# integration/ffi/krb5/main

Real MIT Kerberos KDC (`krb5kdc`) & `libgssapi_krb5.so.2` / `GSS.framework` integration suite
exercising `ffi/krb5` against a genuine Kerberos realm (`TERRANE.TEST`) and live TGT ticket cache
(`KRB5CCNAME`).

## Permissions
- Only: `alloc, clock, fs, io, ffi`

## Dependencies
- `std/core` (allow: `pure`)
- `std/cli` (allow: `alloc`)
- `ffi/krb5` (allow: `alloc, ffi`)

## Behavior

### `main() -> int`
Negotiates both a raw Kerberos 5 AP-REQ token (`--out-krb5 <path>`) and an RFC 4178 SPNEGO
Negotiate token (`--out-spnego <path>`) for `--spn <service@host>` via real `libgssapi_krb5.so.2`
(`13`-arg `gss_init_sec_context`), writing the raw DER tokens to disk for cryptographic server-side
verification via `gss_accept_sec_context`.
- Unchecked: `live MIT Kerberos KDC integration suite`
