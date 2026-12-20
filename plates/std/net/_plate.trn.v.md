# std/net

Capability-confined networking plate providing virtualized `SimNet` sockets (`std/net/socket`),
Z3-verified RFC 1035 DNS resolution (`std/net/dns`), and native outbound TCP sockets
(`std/net/tcp`).

## Permissions
- Only: `alloc, async, fs, net`

## Limits
- Wasm size: <= 20 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked
