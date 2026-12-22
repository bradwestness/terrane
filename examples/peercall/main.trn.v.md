# peercall/main

Standalone native Pave + RFC 6455 WebSocket room signaling server for **PeerCall** (`peercall`).
Serves the compiled PWA shell (`GET /`), W3C Web App Manifest (`GET /manifest.webmanifest`),
Service Worker (`GET /sw.js`), content-hashed static assets (`GET /static/*`), health endpoint
(`GET /healthz`), and non-blocking multi-peer WebSocket room relay (`GET /ws?room=<id>&name=<nick>`).

## Permissions
- Only: `alloc, clock, rng, fs, io, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/io` (allow: `alloc, io`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, net`)
- `std/html` (allow: `alloc`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/http` (allow: `alloc, clock, fs, net, rng`)
- `ext/pave` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)
- `ext/config` (allow: `alloc, fs, io`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 45
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `main(args: bytes) -> int`

Runs the PeerCall CLI (`serve [--host H] [--port P] [--dev]`, `probe`, `help`) and returns `0`
on success or non-zero on startup error.

- Unchecked: `example application I/O or stateful demo handler`
