# Standard Library (`std/`) & Structured Async Architecture

Terrane deliberately avoids a monolithic, ambient-authority Base Class Library (BCL) and avoids ad-hoc detached threads or hidden runtime schedulers. Instead, standard library functionality and asynchronous concurrency are built directly on Terrane's **capability effect rows**, **monotonic `_plate.trn.v.md` ceilings**, and the **WebAssembly Component Model (WASI 0.2 / 0.3)**.

---

## 1. Capability-Stratified Standard Library (`std/`)

Every `std/` module is a standalone Terrane Plate (`plates/std/<subplate>/*.trn.v.md` + `plates/std/<subplate>/.trn/*.trn`, or a hash-pinned polyglot `.wasm` component) stratified into three strict capability tiers enforced by `plates/std/_plate.trn.v.md`:

| Tier | Namespaces | Allowed Effects (`eff`) | Capabilities & Guarantees |
| :--- | :--- | :--- | :--- |
| **Tier 0 — Core** *(Shipped)* | `std/core/*` (`cursor`, `fmt`, `hash`, `parse`, `slice`, `utf8`) | `(eff)` *(pure)* | Zero heap allocation, zero I/O, 100% Z3 bounds-proved (`0 B` arena). Includes little-endian decoding, sub-slice equality, ASCII trimming, and substring search (`cursor`). Works identically in bare-metal AOT, WebAssembly runtimes, and browsers. |
| **Tier 1 — Alloc** *(Shipped)* | `std/alloc/*` (`byte_buf`, `deque`, `heap`, `leb128`, `map`, `result`, `set`, `str_buf`, `str_map`, `vec`, `btree_map`, `bitset`, `blake3`, `sha256`, `clock_cache`), `std/cli/args`, `std/json/*`, `std/html/builder` | `(eff alloc)` | Hardened growable arena containers, cryptographic hashes, codecs, ergonomic CLI argument parsing (`std/cli/args` with `--flag=val`, `-f val`, `--` end-of-options, and unknown-flag detection), RFC 8259 JSON (`std/json`), and Z3-verified XSS-safe HTML5 `HtmlBuilder` (`std/html/builder` — tag balance and attribute-placement state proved statically). Zero ambient OS authority, 100% deterministic. |
| **Tier 2 — Host & DST** *(Shipped)* | `std/io/{console,term}`, `std/time/clock`, `std/rand/prng`, `std/async/*`, `std/fs/file`, `std/http/{client,server}`, `std/db/store`, `std/net/socket`, `std/sim/world` | `(eff io)`, `(eff clock)`, `(eff rng)`, `(eff async)`, `(eff fs)`, `(eff http)`, `(eff db)`, `(eff net)`, `(eff alloc)` | Interactive console & TTY-aware terminal UI (`std/io/console::{print,println,eprint,eprintln,read_line,read_all,prompt,prompt_default,is_tty,env_get}`, `std/io/term` ANSI styling & interactive prompts honoring `NO_COLOR` > `CLICOLOR_FORCE` > `TERM=dumb` > `is_tty`), capability-gated virtualized host plates (`SimChan`, `SimFs`, `SimHttp`, `std/http/server`, `SimDb`, `SimNet`, clock, PRNG), and the `std/sim/world` discrete-event DST engine with zero bytecode rewriting. |

All tiers are bundled under the **`std` meta-plate** (`plates/std/_plate.trn.v.md`, **44 terranes across 14 sub-plates**), and consumers narrow access via **static capability attenuation** (`- std (allow: pure)` exposes only `std/core`; `- std (allow: alloc)` adds `std/alloc`, `std/cli`, `std/json`, and `std/html`; `- std (allow: alloc, io)` adds `std/io/{console,term}`; `- std (allow: alloc, async)` unlocks `std/async`; `- std (allow: alloc, fs)` unlocks `std/fs`; `- std (allow: alloc, async, http)` unlocks `std/http`; `- std (allow: alloc, db)` unlocks `std/db`; `- std (allow: alloc, async, net)` unlocks `std/net`; `- std (allow: alloc, rng)` adds `std/sim/world`). Framework-specific extensions compose on top as first-party extension Plates under `plates/ext/` (for example, **Pave** in `plates/ext/pave/` — see [[Pave Web Framework|Pave-Web-Framework]] — composes `std/html/builder` and `std/http/server` using cross-plate `ns::Type` signatures with automatic inherited `## Invariants`, alongside `ext/http`, `ext/resilience`, `ext/storage`, `ext/sqlite`, `ext/cli`, and `ext/brotli`).

### Why Stratified Beats a Monolithic BCL
1. **Least-privilege by construction:** Importing `std/core/utf8` or `std/alloc/json` cannot silently pull in filesystem or network authority. A directory's `_plate.trn.v.md` (e.g., `Only: alloc`) statically forbids any module in that subtree from linking Tier-2 host capabilities.
2. **Tiny `.wasm` footprints:** Pure and arena modules tree-shake cleanly to hundreds of bytes rather than pulling in megabytes of runtime machinery.
3. **Polyglot Wasm Component Escape Hatch:** Terrane does not need to reimplement Z3, SQLite, TLS, regex engines, or media codecs from scratch. Any language that compiles to a WebAssembly Component (C/C++, Zig, Go, MoonBit, etc.) can dock into Terrane via its `.wit` contract under the exact same capability attenuation rules.

---

## 2. Structured Async & Concurrency *(Shipped Core + WASI 0.3 Path)*

Concurrency in Terrane is **explicit in the effect system**, **lexically structured**, **Z3-verified**, and **deterministically simulatable** out of the box (see `examples/snippets/async_hedged_fetch.trn.v.md` + `examples/snippets/.trn/async_hedged_fetch.trn`: `25/25` Z3 proofs, `161` scenarios including `### Simulate (50 seeds)`, `894 B` `.wasm`, `0 B` arena).

### Explicit `async` Effect
Functions that can suspend or fork structured tasks declare `async` alongside the host capabilities they use:

```lisp
(fn fetch_with_timeout
  (params (val latency_ms i64) (val timeout_ms i64) (val payload i64))
  (eff async io)
  (req (and (ge latency_ms 0) (le latency_ms MAX_LATENCY_MS)))
  (req (and (ge timeout_ms 0) (le timeout_ms MAX_LATENCY_MS)))
  (req (ge payload 0))
  (ens (or (eq result payload) (eq result TIMEOUT_CODE)))
  (ret i64)
  (body
    (scope
      (ret (race (call timed_work latency_ms payload) (call deadline timeout_ms))))))
```

- Pure synchronous functions `(eff)` or `(eff alloc)` can **never** suspend or block unexpectedly.
- An agent cannot accidentally call a blocking/async operation inside a synchronous hot path without `terrane-check` rejecting the missing `async` capability (`E0301`), and `Only: none` / `Only: alloc` in `.trn.v.md` automatically denies `async`.

### Structured Concurrency Primitives
Terrane forbids detached "fire-and-forget" background tasks (`tokio::spawn` / `Task.Run`):

- **`(scope <stmts>... )`:** Introduces a lexically scoped concurrency region. All child tasks complete or cancel before leaving `(scope ...)`, and scope-local `let` bindings never escape.
- **`(join (let a <expr_a>) (let b <expr_b>))`:** Runs both branches concurrently with static data-race freedom (`E0204` rejects conflicting `mut`/`mv` aliasing across branches). In the deterministic virtual async runtime, branch start order is fuzzed by the simulation seed and virtual time advances by `max(dt_a, dt_b)`.
- **`(race <expr_a> <expr_b>)`:** Runs both branches in isolated virtual-time & output snapshots, returns the faster branch (`min(dt_a, dt_b)`, with seeded tie-breaking), deterministically cancels and discards the slower branch's `io`/`stdout` (`RunResult.async_cancellations`), and is modeled in Z3 as a nondeterministic choice so postconditions must hold regardless of which branch wins.
- **`(host async.sleep_ms <ms>)` & `(host async.yield)`:** Advances the active fiber's virtual clock (`Z3` statically proves `ms >= 0`) or yields cooperatively.
- **`(host chan.new cap)` / `chan.send` / `chan.recv` / `chan.close` / `chan.len` / `chan.is_closed` (`std/async/stream`):** Backpressured bounded FIFO `stream<list<u8>>` channels with Z3-verified capacity (`1 <= cap <= 1024`), explicit backpressure rejection (`chan.send` returns `false` when full), half-close draining semantics, and WASI Preview 3 `.wit` ABI emission (`plates/compiler/.trn/orchestrator.trn::emit_wit`).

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

As Terrane applications move up from low-level math and containers into real-world business logic (checkout pipelines, webhook processors, job schedulers), human-audited `.trn.v.md` specs combine **three complementary verification layers** instead of trying to prove external network uptime with SMT:

1. **Capability Confinement (`## Permissions` & `## Dependencies`):** Physically prevents data exfiltration or ambient side effects (`Only: alloc, async, clock, http(api.stripe.com), db(orders)`).
2. **Domain & State-Machine Invariants (Z3-proved):** Proves algebraic and state-transition rules across every code path (`discount <= subtotal`, `total == subtotal - discount + tax >= 0`, bounded retry counts, valid status transitions).
3. **Virtualized World Scenarios & Multi-Seed Chaos Simulation (`### Simulate`):** Drives the real compiled `.wasm` against virtualized `clock`/`rng`/`http`/`db` capabilities under deterministic fault injection (503s, timeouts, packet drops, duplicate deliveries), giving AI agents an instant, deterministic, single-seed-reproducible feedback loop even at the highest application layers.

See `examples/snippets/telemetry_sim.trn.v.md` + `examples/snippets/.trn/telemetry_sim.trn` (combining `std/alloc/vec`, `std/alloc/map`, `std/time/clock`, `std/rand/prng`, and `std/io/console`) and `examples/snippets/retry_broker.trn.v.md` + `examples/snippets/.trn/retry_broker.trn` (idempotent at-least-once payment/webhook retry broker running inside `std/sim/world` and verified across **200 multi-seed chaos runs** via `### Simulate (50 seeds)`).
