# skypulse/main

Entrypoint for **SkyPulse** — Live Bluesky Jetstream Firehose Telemetry & Radar Console.
Combines outbound pure-Terrane TLS 1.3 WebSockets (`ext/http/ws`), multi-event Server-Sent Events
(`ext/http/stream`), Pave compiled views & native Wasm HATEOAS (`ext/pave`), and unified browser
Terrane WebAssembly (`ext/browser` + `skypulse/client` -> `assets/client.wasm`).

## Permissions
- Only: `alloc, clock, rng, fs, io, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
- `std/net` (allow: `alloc, fs, net`)
- `std/http` (allow: `alloc, net`)
- `ext/tls` (allow: `alloc, clock, fs, net, rng`)
- `ext/http` (allow: `alloc, clock, fs, net, rng`)
- `ext/pave` (allow: `alloc`)
- `ext/browser` (allow: `alloc`)
- `ext/config` (allow: `alloc, fs, io`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 45
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `main(args: bytes) -> int`

Runs SkyPulse (`serve` by default, or `probe` to sample 25 events from Bluesky Jetstream or
`--mock` and print a live telemetry summary).

- Unchecked: `example application I/O or stateful demo handler`
