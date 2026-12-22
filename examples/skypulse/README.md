# SkyPulse — Live Bluesky Jetstream Radar (Pave + SSE + `wss://` + Browser Terrane Wasm)

**SkyPulse** is a ~335 KB zero-dependency native Terrane web application that connects directly to
Bluesky's public, zero-auth **Jetstream** firehose (`wss://jetstream2.us-east.bsky.network/subscribe`)
using Terrane's pure-Terrane TLS 1.3 RFC 6455 WebSocket client (`ext/http/ws`), computes live
network telemetry in real time, and drives a zero-inline-JS **Pave** dashboard powered by
declarative `[pave-sse]`/`[pave-get]` swaps and a single unified **13 KB Terrane WebAssembly**
browser controller (`assets/client.wasm`, `Only: alloc, dom`).

## What It Demonstrates

- **Outbound TLS 1.3 WebSockets (`ext/http/ws`):** Connects natively to Bluesky Jetstream (`wss://`) with pure-Terrane TLS 1.3 (`ChaCha20-Poly1305` / `AES-128-GCM`), X.509 RSA-PSS certificate verification against OS root CAs, and RFC 6455 framing — zero OpenSSL, zero Node, zero third-party proxies.
- **Declarative Pave HATEOAS + Shared SSE (`ext/pave` + `views/spotlight.html`):** Live KPIs (`pave-sse-swap="stats"`), fixed-height post spotlight (`pave-sse-swap="post" pave-swap="afterbegin" pave-max-children="25"`), filter form, Clear button, and clickable live language pills (`pave-get="/stream?lang=..."`) work purely through HTML attributes on Pave's verified Wasm driver — zero hand-written inline JS event-listener glue.
- **Unified Browser Terrane WebAssembly (`skypulse/client` -> `assets/client.wasm`, 13 KB, `Only: alloc, dom`, 112/112 Z3 proofs):**
  - Imports shared pure-Terrane `skypulse/radar` (`Only: alloc`, 169/169 proofs) to render interactive 60 FPS hover-scrubbable SVG sparklines and burst badges (`CALM` / `STEADY` / `SURGE!`) via `dom::on("#radar-wrap", "pointermove", ...)`.
  - Subscribes to `series` / `terms` / `open` / `error` on Pave's shared `EventSource` (`dom::on_sse`) and coordinates the topbar Pause toggle (`#pause-btn`).
  - Drives an interactive **3D Trending Word Cloud** (`assets/wordcloud3d.js`, Three.js WebGL with automatic zero-dep 3D `<canvas>` fallback) via bidirectional JS ↔ Terrane closure interop (`dom::js_call("renderWordCloud3D", ...)` + `dom::js_call_cb("bindWordCloud3D", ...)`): tapping any orbiting 3D word invokes the live capturing Terrane closure directly through `__indirect_function_table`, fetching and swapping `#spotlight-panel` via `dom::fetch` + `dom::swap` so Pave reconnects the SSE feed seamlessly without resetting the 3D canvas.

## Quick Start

```bash
# 1. Verify all Z3 contracts (pulse, radar, client, and main)
terrane verify examples/skypulse

# 2. (Optional) Re-emit the unified browser WebAssembly module from source
terrane emit examples/skypulse/client.trn.v.md -o examples/skypulse/assets/client.wasm

# 3. Compile to a standalone ~335 KB native executable
terrane build examples/skypulse --native -o /tmp/skypulse

# 4. Run a quick CLI probe against the live Bluesky Jetstream firehose
/tmp/skypulse probe

# 5. Start the live SkyPulse web console (open http://127.0.0.1:8080)
/tmp/skypulse serve --port 8080

# Offline / deterministic simulation mode (no internet required)
/tmp/skypulse serve --mock --port 8080
```

## Configuration

| Flag | Env Var | Default | Description |
| --- | --- | --- | --- |
| `--host` | `SKYPULSE_HOST` | `127.0.0.1` | HTTP bind address |
| `--port` | `SKYPULSE_PORT` | `8080` | HTTP listen port (`0` for ephemeral) |
| `--ws-host` | `SKYPULSE_WS_HOST` | `jetstream2.us-east.bsky.network` | Upstream Jetstream WebSocket host |
| `--ws-port` | `SKYPULSE_WS_PORT` | `443` | Upstream WebSocket port |
| `--ws-tls` | `SKYPULSE_WS_TLS` | `true` | Use TLS 1.3 (`wss://`) when `true`, cleartext `ws://` when `false` |
| `--mock` | `SKYPULSE_MOCK` | `false` | Use built-in deterministic simulated Bluesky firehose |
| `--dev` | `SKYPULSE_DEV` | `false` | Enable `/__dev/boot` live reload for `terrane dev` |

## Cross-Compilation

```bash
terrane build examples/skypulse --target linux-arm64    -o dist/skypulse-linux-arm64
terrane build examples/skypulse --target macos-arm64    -o dist/skypulse-macos-arm64
terrane build examples/skypulse --target windows-x86_64 -o dist/skypulse-win64.exe
```
