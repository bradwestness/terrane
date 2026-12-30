# std/net

Capability-confined networking plate providing virtualized `SimNet` sockets (`std/net/socket`),
Z3-verified RFC 1035/3596 IPv4/IPv6 DNS resolution (`std/net/dns`), native dual-stack
IPv4/IPv6 TCP sockets with optional Linux kTLS offload (`std/net/tcp`), and dual-stack
server/client UDP sockets (`std/net/udp`).

## Permissions
- Only: `alloc, async, fs, net`

## Limits
- Wasm size: <= 28 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked
