# Terrane Examples

Standalone sample projects and VerifiedMark demos illustrating real Terrane applications.
The core Terrane standard library, compiler, native backends, Wasm runtime, and CLI live under
[`plates/`](../plates/).

## Sample Projects

| Project | Description | Capabilities |
| --- | --- | --- |
| [`examples/greeter/`](greeter/) | Single-file native CLI app with `--help`, `--version`, flags, options, positionals, and strict validation via `std/cli/args` + `std/io/console`. | `alloc, io` |
| [`examples/orders_api/`](orders_api/) | Capability-confined HTTP JSON API (`## Routes`) with OpenAPI 3.1 export and contract test suite. | `alloc, io, http, db` |
| [`examples/htmx/`](htmx/) | Composable HTMX HTML5 attribute & fragment builder built on `std/html` and `std/http` with inherited cross-plate invariants. | `alloc` |
| [`examples/payments/`](payments/) | Interface-bound payment gateway & deterministic stub demonstrating `## Bindings` dependency injection. | `alloc` |
| [`examples/snippets/`](snippets/) | Single-module VerifiedMark specs powering the docs & interactive WebAssembly playground (`order_fsm`, `async_hedged_fetch`, `retry_broker`, `telemetry_sim`, `ring_math`, `geometry`, `caesar_cipher`, etc.). | varies |

## Quick Start

```bash
# Build & run a single-file native CLI executable
cd examples/greeter
terrane verify .
terrane build . --native -o greeter
./greeter --greeting Howdy --loud -n 2 Alice
```
