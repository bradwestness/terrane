# peercall

**PeerCall** — Private 1:1 Web Chat, Video Call ("FaceTime"), and File Drop Progressive Web App
(PWA) built with **Pave** (`ext/pave`), `ext/http/ws` (pure-Terrane RFC 6455 WebSocket room
signaling), and `ext/browser/{pwa,device}` (PWA Manifest + Service Worker, Camera & Microphone
`getUserMedia`, WebRTC `RTCPeerConnection`, Files API, Web Notifications, and Clipboard).

Zero third-party signaling servers, zero npm packages, and **zero hand-written inline JavaScript**:
the entire interactive client is auto-compiled from Z3-verified Terrane (`client/app.trn.v.md`,
`Only: alloc, dom`) and mounted via `@wasm('app', ...)`.

## Permissions
- Only: `alloc, clock, rng, fs, io, net, dom`

## Assets
- `/static/` <- `assets/` (embed)

## Config
| Key | Type | Default | Env | Flag | Constraints |
| --- | --- | --- | --- | --- | --- |
| `host` | `bytes` | `"127.0.0.1"` | `PEERCALL_HOST` | `--host` | non-empty |
| `port` | `int` | `8080` | `PEERCALL_PORT` | `--port` | `0..=65535` |
| `dev` | `bool` | `false` | `PEERCALL_DEV` | `--dev` | |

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
- `ext/browser` (allow: `alloc, dom`)
- `ext/config` (allow: `alloc, fs, io`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 45
- Max file lines: <= 1,200
- Overflow: checked
