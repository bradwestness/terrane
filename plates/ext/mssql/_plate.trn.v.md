# ext/mssql

Pure-Terrane, Z3-verified Microsoft SQL Server & Azure SQL wire protocol client implementing
open MS-TDS 8.0 (strict TLS 1.3 before PRELOGIN) and MS-TDS 7.4 over dual-stack TCP
(`std/net/tcp`) and pure-Terrane TLS 1.3 (`ext/tls`). Includes UTF-16LE & `LOGIN7` password
obfuscation (`ext/mssql/utf16`), MS-TDS packet framing, `PRELOGIN`, `LOGIN7` SQL Auth & Entra ID
OAuth (`FEDAUTH`), `SQL_BATCH`, parameterized `sp_executesql` RPCs consuming `ext/sql/driver`
TLV parameters, and tabular resultstream decoding (`ext/mssql/tds`), plus a high-level client
with transaction closures (`ext/mssql/client`).

## Permissions
- Only: `alloc, clock, fs, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/net` (allow: `alloc, fs, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/sql` (allow: `alloc`)

## Limits
- Wasm size: <= 256 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked
- Max fn branches: <= 35
- Max file lines: <= 500
