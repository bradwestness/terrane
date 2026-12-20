# std/http

Capability-confined virtualized HTTP client (`client`, `SimHttp`), HTTP server response/routing toolkit (`server`), pure HTTP/1.1 wire codec (`wire`), and standalone native TCP HTTP/1.1 server (`serve`).

## Permissions
- Only: `alloc, async, http, net`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked
