# Standard Library (`std/`) & Structured Async Architecture

Terrane deliberately avoids a monolithic, ambient-authority Base Class Library (BCL) and avoids ad-hoc detached threads or hidden runtime schedulers. Instead, standard library functionality and asynchronous concurrency are built directly on Terrane's **capability effect rows**, **monotonic `_policy.trnspec.md` ceilings**, and the **WebAssembly Component Model (WASI 0.2 / 0.3)**.

---

## 1. Capability-Stratified Standard Library (`std/`)

Every `std/` module is a normal namespaced Terrane component (`.trnspec.md` + `.trn`, or a hash-pinned polyglot `.wasm` component) stratified into three strict capability tiers enforced by `specs/std/_policy.trnspec.md`:

| Tier | Namespaces | Allowed Effects (`eff`) | Capabilities & Guarantees |
| :--- | :--- | :--- | :--- |
| **Tier 0 — Core** *(Shipped)* | `std/core/*` (`fmt`, `hash`, `parse`, `slice`, `utf8`) | `(eff)` *(pure)* | Zero heap allocation, zero I/O, 100% Z3 bounds-proved (`0 B` arena). Works identically in bare-metal AOT, Wasmtime, and browsers. |
| **Tier 1 — Alloc** *(Shipped)* | `std/alloc/*` (`byte_buf`, `heap`, `leb128`, `map`, `result`, `vec`) | `(eff alloc)` | Hardened Rust-like growable arena containers, deterministic FIFO-tie-breaking `MinHeapI64`, tagged `OptionI64`/`ResultI64` & codecs (`ByteBuf`, `VecI64`, `MapI64`). Zero ambient OS authority, 100% deterministic. |
| **Tier 2 — Host & DST** *(Shipped + Expanding)* | `std/io/console`, `std/time/clock`, `std/rand/prng`, `std/sim/world` *(shipped)*; `std/fs`, `std/net`, `std/http` *(next)* | `(eff io)`, `(eff clock)`, `(eff rng)`, `(eff alloc)`, `(eff async)` | Thin, capability-gated virtualized host plates plus the Terrane-native `std/sim/world` discrete-event DST engine (virtual clock, jitter, drops, duplicates, fault injection) with zero bytecode rewriting. |

All tiers are bundled under the **`std` meta-plate** (`specs/std/_plate.trnspec.md`, **15/15 terranes, 454/454 Z3 proofs**), and consumers narrow access via **static capability attenuation** (`- std (allow: none)` exposes only `std/core`; `- std (allow: alloc)` adds `std/alloc`; `- std (allow: alloc, rng)` adds `std/sim/world`; `- std (allow: alloc, io, clock, rng)` unlocks all host plates).

### Why Stratified Beats a Monolithic BCL
1. **Least-privilege by construction:** Importing `std/core/utf8` or `std/alloc/json` cannot silently pull in filesystem or network authority. A directory's `_policy.trnspec.md` (e.g., `Only: alloc`) statically forbids any module in that subtree from linking Tier-2 host capabilities.
2. **Tiny `.wasm` footprints:** Pure and arena modules tree-shake cleanly to hundreds of bytes rather than pulling in megabytes of runtime machinery.
3. **Polyglot Wasm Component Escape Hatch:** Terrane does not need to reimplement Z3, SQLite, TLS, regex engines, or media codecs from scratch. Any language that compiles to a WebAssembly Component (Rust, C/C++, Zig, Go, MoonBit) can dock into Terrane via its `.wit` contract under the exact same capability attenuation rules.

---

## 2. Structured Async & Concurrency (WASI 0.3 Native)

Concurrency in Terrane is **explicit in the effect system**, **lexically structured**, and **natively aligned with WASI Preview 3 (`future<T>` / `stream<T>`)**.

### Explicit `async` Effect
Functions that can suspend declare `async` alongside the host capabilities they use:

```lisp
(fn fetch_with_timeout
  (params (ref url bytes) (val timeout_ms i64))
  (eff async net clock)
  (req (gt timeout_ms 0))
  (ret i64)
  (body
    (scope
      (race
        (call std/http::get_status url)
        (call std/time::sleep_then_code timeout_ms 408)))))
```

- Pure synchronous functions `(eff)` or `(eff alloc)` can **never** suspend or block unexpectedly.
- An agent cannot accidentally call a blocking/async operation inside a synchronous hot path without the checker (`terrane-check`) rejecting the missing `async` effect.

### Structured Concurrency Primitives Only
Terrane forbids detached "fire-and-forget" background tasks (`tokio::spawn` / `Task.Run`):

- **`(scope ...)`:** Introduces a structured concurrency region. All child tasks spawned inside the scope **must complete or be deterministically cancelled** before control leaves `(scope ...)`. This guarantees borrowed arena references (`ref` / `mut`) outlive every concurrent child task—zero use-after-free and zero leaked tasks.
- **`(join a b ...)`:** Runs expressions concurrently and yields once all complete.
- **`(race a b ...)`:** Runs expressions concurrently, returns the first result, and deterministically cancels & drains the losing branches (enabling composable timeouts and hedging).
- **Backpressured `stream<T>` & bounded `chan<T>`:** No unbounded in-memory queues that silently OOM under load.

### Native WASI 0.3 Lowering
Instead of bundling a multi-megabyte async runtime inside every `.wasm` module, Terrane lowers `async` functions, `future<T>`, and `stream<T>` directly onto the **WASI Preview 3 Component Model async ABI**. The host runtime (Wasmtime/Tokio on servers, browser event loop in JS, or a deterministic virtual simulator in tests) drives all I/O readiness and task scheduling uniformly across language boundaries.

---

## 3. Zero-Rewrite Deterministic Simulation Testing (`terrane sim`)

Because every source of non-determinism in Terrane (`async`, `clock`, `rng`, `io`, `net`, `fs`) enters strictly through declared capability imports—never via ambient OS threads or direct syscalls—**every concurrent Terrane program is deterministically simulatable with zero bytecode/IL rewriting**:

- **Production host:** Links `wasi:clocks`, `wasi:sockets`, `wasi:http`, and `wasi:random` to real OS/browser async I/O.
- **Simulation host (`terrane sim --seeds 1000 --fault-rate 0.1`):** Replaces those exact imports with a single-threaded discrete-event simulator:
  - **Virtual clock:** `(sleep_ms 60000)` advances simulated time in nanoseconds of wall time.
  - **Seeded task interleaving:** Ready futures are polled in a deterministic order driven by the 64-bit `xorshift64*` seed.
  - **Virtual network & fault injection:** Deterministically injects packet drops, latency jitter, partitions, reorderings, and timeouts while asserting Z3/spec invariants after every step.
  - **One-seed replay:** Any discovered race condition, deadlock, or invariant violation replays bit-for-bit identically from `--seed <N>` on any OS or in the browser playground.

---

## 4. Higher-Level Business-Logic Specs (Z3 + DST Together)

As Terrane applications move up from low-level math and containers into real-world business logic (checkout pipelines, webhook processors, job schedulers), human-audited `.trnspec.md` specs combine **three complementary verification layers** instead of trying to prove external network uptime with SMT:

1. **Capability Confinement (`## Permissions` & `## Dependencies`):** Physically prevents data exfiltration or ambient side effects (`Only: alloc, async, clock, http(api.stripe.com), db(orders)`).
2. **Domain & State-Machine Invariants (Z3-proved):** Proves algebraic and state-transition rules across every code path (`discount <= subtotal`, `total == subtotal - discount + tax >= 0`, bounded retry counts, valid status transitions).
3. **Virtualized World Scenarios & Multi-Seed Chaos Simulation (`### Simulate`):** Drives the real compiled `.wasm` against virtualized `clock`/`rng`/`http`/`db` capabilities under deterministic fault injection (503s, timeouts, packet drops, duplicate deliveries), giving AI agents an instant, deterministic, single-seed-reproducible feedback loop even at the highest application layers.

See `examples/telemetry_sim.trn` + `specs/telemetry_sim.trnspec.md` (combining `std/alloc/vec`, `std/alloc/map`, `std/time/clock`, `std/rand/prng`, and `std/io/console`) and `examples/retry_broker.trn` + `specs/retry_broker.trnspec.md` (idempotent at-least-once payment/webhook retry broker running inside `std/sim/world` and verified across **200 multi-seed chaos runs** via `### Simulate (50 seeds)`).
