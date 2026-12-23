# PeerCall — Private 1:1 Web Chat, Video Call & File Drop PWA

**PeerCall** is a self-hosted Progressive Web App (PWA) for private 1:1 video/audio calling
("FaceTime-style" WebRTC), live chat, and direct file sharing built entirely in Terrane with
**Pave** (`ext/pave`), `ext/http/ws` (pure-Terrane RFC 6455 WebSocket signaling), and
`ext/browser/{pwa,device}` — with **zero npm packages**, **zero third-party signaling relays**,
and **zero hand-written inline JavaScript**.

## What It Showcases

- **Reusable Browser PWA & Hardware Hooks (`ext/browser/{pwa,device}`):**
  - **PWA Manifest & Service Worker** (`pwa_manifest_response`, `pwa_service_worker_response`, `pwa_head_tags`, `device::register_sw`) for home-screen install and offline shell caching
  - **Camera & Microphone** (`device::media_start`, `media_toggle_mic`, `media_toggle_cam`, `media_stop`) via `navigator.mediaDevices.getUserMedia`
  - **1:1 WebRTC Video & Audio** (`device::rtc_init`, `rtc_create_offer`, `rtc_handle_offer`, `rtc_handle_answer`, `rtc_add_ice`, `rtc_hangup`) with automatic trickle ICE and peer-to-peer media
  - **Files API** (`device::file_pick`, `device::file_save`) using the File System Access API with `<input type="file">` & Blob download fallback for desktop and mobile browsers
  - **Web Notifications** (`device::notify_request`, `device::notify_send`) alerting on incoming messages, calls, and shared files
  - **Clipboard API** (`device::clipboard_write`) for one-click room invite links (`/?room=<name>`)
  - **Browser WebSockets** (`device::ws_connect`, `ws_send`, `ws_close`) auto-upgrading `ws://` -> `wss://` on HTTPS
- **Auto-Bundled Z3-Verified Browser Terrane Wasm (`client/app.trn.v.md` -> `@wasm('app', bridge='TerraneDevice.createBridge', ...)`, `Only: alloc, dom`):**
  - All room state, WebRTC offer/answer/ICE signaling, XSS-escaped chat bubbles, bounded file-card storage, and hardware button toggles compile automatically during `terrane build` (zero checked-in `.wasm` binaries) and load via `WebAssembly.instantiateStreaming`
- **Standalone Native Signaling & PWA Server (`main.trn.v.md`):**
  - Single ~170 KB native binary (`217/217` proofs) serving compiled Pave views, `/manifest.webmanifest`, `/sw.js`, content-hashed `/static/*` assets, `/healthz`, and non-blocking multi-peer RFC 6455 `/ws?room=<id>&name=<nick>` room signaling

## Quick Start

```bash
# 1. Verify both client/app and server specs
terrane verify examples/peercall

# 2. Build and run the standalone native binary (auto-compiles & bundles client/app.trn.v.md)
terrane build examples/peercall --native -o /tmp/peercall
/tmp/peercall serve --host 127.0.0.1 --port 8080
```

Open `http://127.0.0.1:8080` (or expose over HTTPS via `tailscale serve 8080` so camera,
microphone, PWA install, and Web Notifications work seamlessly between your desktop and phone!).

## Configuration

| Env Var | CLI Flag | Default | Description |
| --- | --- | --- | --- |
| `PEERCALL_HOST` | `--host` | `127.0.0.1` | Bind IPv4 address |
| `PEERCALL_PORT` | `--port` | `8080` | HTTP & WebSocket port |
| `PEERCALL_DEV` | `--dev` | `false` | Enable `terrane dev` hot-reload polling |

## Architecture

| File | Role |
| --- | --- |
| [`_plate.trn.v.md`](_plate.trn.v.md) | Plate manifest, embedded `/static/` assets, typed config, and resource ceilings |
| [`client/app.trn.v.md`](client/app.trn.v.md) | `Only: alloc, dom` browser controller auto-compiled & bundled by `terrane build` |
| [`main.trn.v.md`](main.trn.v.md) | Native Pave + RFC 6455 WebSocket room signaling server |
| [`views/page.html`](views/page.html) | Compile-time verified Pave view (zero hand-written inline JS) |
| [`assets/app.css`](assets/app.css) | Retro 90s desktop conferencing 3D beveled desktop + mobile PWA theme |
| [`assets/icon.svg`](assets/icon.svg) | Scalable SVG PWA app icon & favicon |
