# Terrane Examples

Standalone sample projects and VerifiedMark demos illustrating real Terrane applications.
The core Terrane standard library, compiler, native backends, Wasm runtime, and CLI live under
[`plates/`](../plates/).

## Sample Projects

| Project | Description | Capabilities |
| --- | --- | --- |
| [`examples/tfb_bench/`](tfb_bench/) | Multi-core **TechEmpower Framework Benchmarks** HTTP/1.1 server & native load generator (`SO_REUSEPORT`, non-blocking `poll()` `ConnPool`, HTTP/1.1 keep-alive + pipelining, `SIGINT`/`SIGTERM` graceful shutdown, Pave `views/*.html` Fortunes, and embedded SQLite 3.55.0). | `alloc, async, clock, fs, io, net, rng` |
| [`examples/notes/`](notes/) | Flagship **Pave + SQLite** web app pairing compile-time verified `views/*.html`, `## Assets` CSS + Lucide SVGs, `ext/pave/{page,dev}`, and embedded file-backed **SQLite 3.55.0** (`ext/sqlite/db`) compiled into a single native binary. | `alloc, io, fs, clock, net` |
| [`examples/weather/`](weather/) | Real-world Open-Meteo weather & 7-day forecast dashboard built with **Pave** (`ext/pave/{page,hx,dev}`, `## Assets`, `views/*.{html,xml}` templates), `ext/http/{client,middleware,server}`, `ext/storage/cache`, and `ext/cli/app` (HTML + HTMX + RSS feed + CLI). | `alloc, clock, rng, fs, http, io, net` |
| [`examples/todo/`](todo/) | Dual-mode single-file native app sharing Z3-verified domain logic and atomic `std/db/file_store` persistence across a TTY-styled CLI, a **Pave** web app (`ext/pave/page`, `views/*.html`, `## Assets`, HTMX + Pico CSS), and a JSON REST API via `std/http/serve`. | `alloc, io, fs, clock, net` |
| [`examples/polyglot/`](polyglot/) | Polyglot `## Wasm` library import showcase lifting real Rust-compiled pure (`text_kit.wasm`, `Only: alloc`) and WASI Preview 1 (`wasi_kv.wasm`, sandboxed preopen FS) `.wasm` libraries ahead-of-time into a single-file native executable across all 4 targets. | `alloc, io, fs` |
| [`examples/greeter/`](greeter/) | Single-file native CLI app with TTY-aware interactive prompts, `--help`, `--version`, flags, options, positionals, and strict validation via `std/cli/args`, `std/io/console`, and `std/io/term`. | `alloc, io` |
| [`examples/orders_api/`](orders_api/) | Capability-confined HTTP JSON API (`## Routes`) with OpenAPI 3.1 export, contract scenarios, and standalone single-file native HTTP/1.1 server builds (`terrane build examples/orders_api --native -o orders_api`). | `alloc, db` |
| [`examples/payments/`](payments/) | Interface-bound payment gateway & deterministic stub demonstrating `## Bindings` dependency injection. | `alloc` |
| [`examples/snippets/`](snippets/) | Single-module VerifiedMark specs powering the docs & interactive WebAssembly playground (`order_fsm`, `async_hedged_fetch`, `retry_broker`, `telemetry_sim`, `ring_math`, `geometry`, `caesar_cipher`, etc.). | varies |

## Quick Start

```bash
# Build & run the dual-mode Todo app (CLI + live HTMX web UI + JSON API)
cd examples/todo
terrane verify .
terrane build . --native -o todo
./todo add "Try Terrane's standalone HTTP/1.1 server"
./todo serve --port 8080

# Build a standalone native HTTP/1.1 server directly from a ## Routes Plate
terrane build examples/orders_api --native -o orders_api
./orders_api --port 8080
```
