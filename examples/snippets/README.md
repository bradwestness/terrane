# `examples/snippets` — Single-File VerifiedMark Language & Playground Specs

Focused single-module VerifiedMark specifications (`.trn.v.md`) paired with hidden canonical
implementations (`.trn/*.trn`). These specs power the documentation walkthroughs and the live
in-browser WebAssembly playground on the Terrane site.

## Spec Index

| Spec | Highlights |
| --- | --- |
| [`hello_world.trn.v.md`](hello_world.trn.v.md) | Minimal pure function with VerifiedMark example table. |
| [`ring_math.trn.v.md`](ring_math.trn.v.md) | Checked-overflow integer math, loop invariants, termination proofs, and 105 verified scenarios. |
| [`arena_sum.trn.v.md`](arena_sum.trn.v.md) | Memory-bounded buffer traversal with Z3 bounds proofs and WIT export. |
| [`byte_scan.trn.v.md`](byte_scan.trn.v.md) | Byte-slice scanning with `load_u8` bounds verification. |
| [`caesar_cipher.trn.v.md`](caesar_cipher.trn.v.md) | Pure byte-transforming cipher with round-trip VerifiedMark tables. |
| [`geometry.trn.v.md`](geometry.trn.v.md) | Struct construction, field access, and geometric invariants. |
| [`order_fsm.trn.v.md`](order_fsm.trn.v.md) | Enum state machine (`switch` / `is` / variant payloads) enforcing valid order transitions. |
| [`std_demo.trn.v.md`](std_demo.trn.v.md) | Composing `std/core` and `std/alloc` standard library modules. |
| [`async_hedged_fetch.trn.v.md`](async_hedged_fetch.trn.v.md) | Structured concurrency (`race` / `par`), `eff async`, and 50-seed deterministic simulation (`### Simulate`). |
| [`retry_broker.trn.v.md`](retry_broker.trn.v.md) | Idempotent at-least-once webhook/payment retry broker verified across 200 multi-seed chaos runs in `std/sim/world`. |
| [`telemetry_sim.trn.v.md`](telemetry_sim.trn.v.md) | Deterministic `std/sim` simulation combining `clock`, `rng`, `vec`, `map`, and `console`. |

## Quick Start

```bash
# Verify every snippet spec with Z3 + WebAssembly example execution
terrane verify examples/snippets

# Inspect a single spec in detail
terrane verify examples/snippets/order_fsm.trn.v.md --json
terrane wit examples/snippets/arena_sum.trn.v.md
terrane emit examples/snippets/.trn/ring_math.trn -o /tmp/ring_math.wasm
```
