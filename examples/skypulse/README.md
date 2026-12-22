# SkyPulse — Live Bluesky Jetstream Radar (SSE + `wss://` + Browser Terrane Wasm)

**SkyPulse** is a ~300 KB zero-dependency native Terrane web application that connects directly to
Bluesky's public, zero-auth **Jetstream** firehose (`wss://jetstream2.us-east.bsky.network/subscribe`)
using Terrane's pure-Terrane TLS 1.3 RFC 6455 WebSocket client (`ext/http/ws`), computes live
network telemetry in real time, and streams multi-event Server-Sent Events (`ext/http/stream`) to a
**Pave** dashboard whose interactive SVG radar chart runs **Terrane-compiled WebAssembly directly
in the browser** (`ext/browser` + `assets/radar.wasm`, 4.3 KB, zero imports).

## What It Demonstrates

- **Outbound TLS 1.3 WebSockets (`ext/http/ws`):** Connects natively to Bluesky Jetstream (`wss://`) with pure-Terrane TLS 1.3 (`ChaCha20-Poly1305` / `AES-128-GCM`), X.509 RSA-PSS certificate verification against OS root CAs, and RFC 6455 framing — zero OpenSSL, zero Node, zero third-party proxies.
- **Multi-Event Server-Sent Events (`ext/http/stream`):** One upstream Jetstream connection fans out live `stats`, `series`, `trends`, `duel`, and filtered `post` events to up to 16 simultaneous browser tabs via `std/http/serve::poll_fds`.
- **Isomorphic Terrane + Browser WebAssembly (`ext/browser` + `skypulse/radar`):** The exact same Z3-verified `Only: alloc` module (`radar.trn`, 169/169 proofs) renders the initial SSR chart natively on the server **and** compiles via `terrane emit examples/skypulse/.trn/radar.trn -o examples/skypulse/assets/radar.wasm` to a **4.3 KB zero-import Core Wasm 1.0 module** loaded in the browser via `TerraneWasm.load(...)` for interactive 60 FPS hover crosshairs and burst detection (`CALM` / `STEADY` / `SURGE!`).
- **Live Telemetry Console:** 30-second sliding firehose velocity chart, clickable trending `#hashtags`, top shared domains, live language mix (`en`/`ja`/`pt`/`es`/`de`/`fr`/`ko`), interactive **2-Keyword Topic Duel** (`cats` vs `dogs` or any two terms), and Pause/Resume **Radar Lock** spotlight feed.

## Quick Start

```bash
# 1. Verify all Z3 contracts (including isomorphic radar.trn, pulse.trn, and main.trn)
terrane verify examples/skypulse

# 2. (Optional) Re-emit the 4.3 KB zero-import browser WebAssembly module from source
terrane emit examples/skypulse/.trn/radar.trn -o examples/skypulse/assets/radar.wasm

# 3. Compile to a standalone ~300 KB native executable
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
