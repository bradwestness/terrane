# std/http

Capability-confined virtualized HTTP client (`client`, `SimHttp`), HTTP server response/routing toolkit (`server`), pure HTTP/1.1 wire codecs (`wire`, `client_wire`), RFC 9110 content-encoding negotiation & bomb-cap helpers (`encoding`), standalone native TCP HTTP/1.1 server (`serve`), and real native HTTP/1.1 + host-backed TLS client (`fetch`).

## Permissions
- Only: `alloc, async, clock, fs, http, net`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
