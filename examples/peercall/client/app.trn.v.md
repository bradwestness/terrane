# peercall/client/app

Z3-verified browser Terrane WebAssembly controller (`examples/peercall/client/app.trn.v.md`,
auto-compiled & fingerprinted during `terrane build` and mounted via `@wasm('app', ...)` with
`Only: alloc, dom`) driving PeerCall's complete 1:1 PWA experience via `ext/browser/device`:
- Registers `/sw.js` Service Worker on mount
- Joins named rooms over `/ws?room=<id>&name=<nick>` with live peer presence badges
- Copies shareable invite URLs (`/?room=<id>`) via the Clipboard API
- Requests and dispatches Web Notifications for incoming chats, calls, and files
- Drives 1:1 WebRTC video/audio calls (`getUserMedia`, SDP offer/answer, trickle ICE, mic/camera
  mute toggles, clean hangup)
- Sends and receives XSS-escaped 1:1 chat bubbles and Files API file cards with one-click download

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `ext/browser` (allow: `alloc, dom`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 1,000,000
- Max fn branches: <= 45
- Overflow: checked

## Behavior

### `format_size(sz: int) -> bytes`

Formats a non-negative byte count `sz` as a compact human-readable label (`"420 B"`, `"18 KB"`,
`"1 MB"`).

- Returns `len(result) >= 3`

### `mount() -> unit`

Registers the `/sw.js` Service Worker, binds all room, notification, invite-copy, call/mic/cam/hangup,
chat, and Files API controls, and auto-connects to the pre-filled room.

- Unchecked: `example application I/O or stateful demo handler`
