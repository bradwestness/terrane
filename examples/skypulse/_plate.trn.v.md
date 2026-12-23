# skypulse

**SkyPulse** — Live Bluesky Jetstream Firehose Telemetry & Radar Console built with Terrane's
pure-Terrane TLS 1.3 RFC 6455 WebSocket client (`ext/http/ws`), Server-Sent Events
(`ext/http/stream`), and **Pave** (`ext/pave`).

Connects directly to Bluesky's public zero-auth Jetstream firehose
(`wss://jetstream2.us-east.bsky.network/subscribe`) with zero external libraries or proxies,
computes rolling 30-second event velocity, trending `#hashtags`/domains, and live language mix,
and drives a zero-inline-JS Pave dashboard with declarative `[pave-sse]`/`[pave-get]` swaps plus
a unified `Only: alloc, dom` browser Terrane `.wasm` controller (`client/app.trn.v.md`,
auto-compiled & mounted via `@wasm('app', ...)`) powering hover-scrubbable SVG sparklines and an
interactive Three.js 3D Trending Word Cloud via bidirectional JS ↔ Terrane closure interop.

## Permissions
- Only: `alloc, clock, rng, fs, io, net, dom`

## Assets
- `/static/` <- `assets/` (embed)

## Config
| Key | Type | Default | Env | Flag | Constraints |
| --- | --- | --- | --- | --- | --- |
| `host` | `bytes` | `"127.0.0.1"` | `SKYPULSE_HOST` | `--host` | non-empty |
| `port` | `int` | `8080` | `SKYPULSE_PORT` | `--port` | `0..=65535` |
| `ws_host` | `bytes` | `"jetstream2.us-east.bsky.network"` | `SKYPULSE_WS_HOST` | `--ws-host` | non-empty |
| `ws_port` | `int` | `443` | `SKYPULSE_WS_PORT` | `--ws-port` | `1..=65535` |
| `ws_tls` | `bool` | `true` | `SKYPULSE_WS_TLS` | `--ws-tls` | |
| `mock` | `bool` | `false` | `SKYPULSE_MOCK` | `--mock` | |
| `dev` | `bool` | `false` | `SKYPULSE_DEV` | `--dev` | |

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/io` (allow: `alloc, io`)
- `std/time` (allow: `clock`)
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
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 45
- Max file lines: <= 1,200
- Overflow: checked
