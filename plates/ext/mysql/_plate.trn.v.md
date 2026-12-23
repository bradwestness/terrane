# ext/mysql

Pure-Terrane, Z3-verified MySQL / MariaDB / TiDB binary TCP protocol client over dual-stack
TCP (`std/net/tcp`) and pure-Terrane TLS 1.3 STARTTLS (`ext/tls`). Implements
`caching_sha2_password`, `mysql_native_password`, and TLS-gated `mysql_clear_password`
authentication (`ext/mysql/auth`), MySQL protocol 4.1 framing, `Initial Handshake v10`,
`SSLRequest`, `HandshakeResponse41`, `COM_QUERY`, binary prepared statements
(`COM_STMT_PREPARE`, `COM_STMT_EXECUTE` consuming `ext/sql/driver` & `ext/cel/sql` TLV
parameters, `COM_STMT_CLOSE`), and text/binary row decoding (`ext/mysql/wire`), plus a
high-level client with closure-ergonomic transactions (`ext/mysql/client`).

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
