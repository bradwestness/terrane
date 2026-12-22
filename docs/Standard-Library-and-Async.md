# Standard Library (`std/`) & Structured Async Architecture

Terrane deliberately avoids a monolithic, ambient-authority Base Class Library (BCL) and avoids ad-hoc detached threads or hidden runtime schedulers. Instead, standard library functionality and asynchronous concurrency are built directly on Terrane's **capability effect rows**, **monotonic `_plate.trn.v.md` ceilings**, and the **WebAssembly Component Model (WASI 0.2 / 0.3)**.

---

## 1. Capability-Stratified Standard Library (`std/`)

Every `std/` module is a standalone Terrane Plate (`plates/std/<subplate>/*.trn.v.md` + `plates/std/<subplate>/.trn/*.trn`) stratified into three strict capability tiers enforced by `plates/std/_plate.trn.v.md` (**87 terranes across 21 sub-plates**, `<= 32 KB` Wasm ceiling):

| Tier | Sub-Plates | Allowed Effects (`eff`) | Capabilities & Guarantees |
| :--- | :--- | :--- | :--- |
| **Tier 0 — Core** | `std/core/*` (8 modules: `cursor`, `fmt`, `hash`, `parse`, `slice`, `utf8`, ...), `std/math/float` (1) | `(eff)` *(pure)* | Zero heap allocation, zero I/O, 100% Z3 bounds-proved (`0 B` arena). Little-endian decoding, sub-slice equality, ASCII trimming, substring/byte search, plus pure IEEE-754 `f64` math & double-precision transcendentals (`exp`, `ln`, `pow`, `sin`, `cos`, `tan`, `atan`, `atan2`, `hypot`). Works identically in bare-metal AOT, WebAssembly runtimes, and browsers. |
| **Tier 1 — Alloc** | `std/alloc/*` (17), `std/math/decimal` (1), `std/cli` (1), `std/text/{str,regex,url}` (3), `std/time/datetime` (1), `std/compress` (6), `std/json` (2), `std/toml` (1), `std/html` (1), `std/proto` (1), `std/crypto/{encoding,mac,chacha20,aes_gcm,kdf,sha512,ed25519,x25519,p256,p384,rsa,x509}` (12) | `(eff alloc)` | Hardened growable arena & OS-reclaimable heap containers (`vec` with `vec_new_heap`/`vec_drop`, `slab` 8-class `SlabPool` + `heap_alloc_*`/`heap_realloc_*`, `heap_map`, `map`, `str_map`, `btree_map`, `deque`, `set`, `bitset`, `byte_buf`, `str_buf`, `heap`, `clock_cache`), Z3-verified exact base-10 fixed-point `Decimal` arithmetic (`std/math/decimal`: 128-bit multi-limb multiply/divide, banker's rounding, `parse_f64`/`format_f64`), experimental unaudited cryptographic hashes & primitives (`blake3`, `sha256`, `sha384`, `sha512`, `blake2b`, HMAC/HKDF-SHA256/384, `ChaCha20-Poly1305`, table-free constant-time `AES-128/256-GCM`, PBKDF2-SHA256, Argon2id + PHC, Ed25519, X25519, ECDSA P-256 & P-384, P-256 ECDH, RSA-PKCS1 SHA-256/384/512, RSA-PSS SHA-256/384, strict ASN.1 DER/PEM/X.509 v3/PKCS#8, Base64/Base64URL, constant-time `ct_eq`/`zeroize`), codecs (`leb128`, `std/compress` zlib/gzip/deflate/zstd/CRC-32/CRC-32C, `std/proto/wire` Protobuf v3 varint/zigzag/fixed/length-delimited/packed/unknown-field codec), CLI arg parsing (`std/cli/args`), RFC 3339 / ISO-8601 civil calendar & IANA timezone arithmetic (`std/time/datetime`), text manipulation, Z3-bounded linear-time Thompson NFA regex (`std/text/regex`, ReDoS-impossible) & RFC 3986 URL/query/form codecs (`std/text/url`), RFC 8259 JSON (`std/json`), TOML v1.0 (`std/toml`), and Z3-verified XSS-safe HTML5 `HtmlBuilder` (`std/html`). Zero ambient OS authority, 100% deterministic. |
| **Tier 2 — Host & DST** | `std/io` (3), `std/time/clock` (1), `std/rand` (1), `std/crypto/{rand,ulid}` (2), `std/async` (8), `std/fs` (4), `std/http` (9), `std/db` (2), `std/net` (3), `std/proc` (1), `std/sim` (1) | `io`, `clock`, `rng`, `async`, `fs`, `http`, `db`, `net`, `proc` (+ `alloc`) | Interactive console, TTY-aware ANSI terminal, and process telemetry / symbolicated panic diagnostics (`std/io/{console,term,sys}`), wall & hardware monotonic clocks (`std/time/clock`), seeded PRNG & OS CSPRNG UUIDv4/ULID/URL tokens (`std/rand`, `std/crypto/{rand,ulid}`), structured channels/threads/atomics (`std/async`), capability-confined filesystem & 4 KB-aligned `log_arena` (`std/fs`), deadline-bounded HTTP/1.1 + RFC 7541 HPACK + RFC 9113 HTTP/2 framing/client/server/encoding (with IPv6 URLs) and `epoll`/`kqueue`/`io_uring` primitives (`std/http`), virtualized & file-backed KV stores (`std/db`), dual-stack IPv4/IPv6 TCP & `A`/`AAAA` UDP DNS (`std/net`), process spawning (`std/proc`), and discrete-event DST (`std/sim/world`). |

Consumers narrow access via **static capability attenuation** in `## Dependencies` (for example `- std (allow: pure)` exposes only `std/core`; `- std (allow: alloc, io)` adds Tier 1 + `std/io`; `- std (allow: alloc, async, net)` unlocks async networking). Run `terrane std list` (or `terrane std list --json`) to inspect every exported signature and required capability.

> **Experimental Cryptography Notice:** `std/crypto` and `ext/tls` are pure-Terrane implementations verified with Z3 bounds/memory proofs and Wycheproof/RFC/OpenSSL test vectors, but have not yet undergone an independent external security audit (and `ext/tls` does not perform CRL/OCSP revocation checks). Treat them as experimental until audited.

### `std/` vs. `plates/ext/`

Keep `plates/std/` strictly unopinionated and compact (`<= 32 KB` Wasm ceiling). Opinionated 90%-case application frameworks and heavyweight codecs live in **`plates/ext/`** (18 first-party sub-plates: `ext/pave`, `ext/http`, `ext/grpc`, `ext/tls`, `ext/auth`, `ext/postgres`, `ext/redis`, `ext/sqlite`, `ext/storage`, `ext/config`, `ext/host`, `ext/log`, `ext/otel`, `ext/resilience`, `ext/cli`, `ext/brotli`, `ext/bench`, `ext/browser`) — see [[Building Apps & Extensions|Building-Apps]] and [[Pave Web Framework|Pave-Web-Framework]].

### Why Stratified Beats a Monolithic BCL
1. **Least-privilege by construction:** Importing `std/core/utf8` or `std/json` cannot silently pull in filesystem or network authority. A directory's `_plate.trn.v.md` (e.g. `Only: alloc`) statically forbids any module in that subtree from linking Tier-2 host capabilities.
2. **Tiny `.wasm` footprints:** Pure and arena modules tree-shake cleanly to hundreds of bytes rather than pulling in megabytes of runtime machinery.
3. **Polyglot Wasm Escape Hatch:** Terrane does not need to reimplement SQLite, full-text search engines, or media codecs from scratch. Any language compiling to Core Wasm 1.0 or a WebAssembly Component can dock into Terrane under the exact same capability attenuation rules.

---

## 2. Structured Async & Concurrency

Concurrency in Terrane is **explicit in the effect system**, **lexically structured**, **Z3-verified**, and **deterministically simulatable** out of the box (see `examples/snippets/async_hedged_fetch.trn.v.md`).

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
- An agent cannot accidentally call an `async` operation inside a synchronous hot path without `terrane check` rejecting the missing capability (`E0301`), and `Only: none` / `Only: alloc` in `.trn.v.md` automatically denies `async`.

### Structured Concurrency Primitives
Terrane forbids detached "fire-and-forget" background tasks (`tokio::spawn` / `Task.Run`):

- **`(scope <stmts>... )`:** Introduces a lexically scoped concurrency region. All child tasks complete or cancel before leaving `(scope ...)`, and scope-local `let` bindings never escape.
- **`(join (let a <expr_a>) (let b <expr_b>))`:** Runs both branches concurrently with static data-race freedom (`E0204` rejects conflicting `mut`/`mv` aliasing across branches). In the deterministic virtual async runtime, branch start order is driven by the simulation seed and virtual time advances by `max(dt_a, dt_b)`.
- **`(race <expr_a> <expr_b>)`:** Runs both branches in isolated virtual-time & output snapshots, returns the faster branch (`min(dt_a, dt_b)`, with seeded tie-breaking), deterministically cancels and discards the slower branch's `io`/`stdout`, and is modeled in Z3 as a nondeterministic choice so postconditions must hold regardless of which branch wins.
- **`(host async.sleep_ms <ms>)` & `(host async.yield)`:** Advances the active fiber's virtual clock (`Z3` statically proves `ms >= 0`) or yields cooperatively.
- **`std/async/stream` (`chan.new` / `chan.send` / `chan.recv` / `chan.close`):** Backpressured bounded FIFO `stream<list<u8>>` channels with Z3-verified capacity (`1 <= cap <= 1024`), explicit backpressure rejection, half-close draining semantics, and WASI Preview 3 `.wit` ABI emission.

---

## 3. Zero-Rewrite Deterministic Simulation Testing (DST)

Because every source of non-determinism in Terrane (`async`, `clock`, `rng`, `io`, `net`, `fs`) enters strictly through declared capability imports—never via ambient OS threads or direct syscalls—**every concurrent Terrane program is deterministically simulatable with zero bytecode rewriting**:

- **Production host:** Links `clock`, `net`, `http`, `fs`, and `rng` capabilities to real OS/browser I/O.
- **Simulation host (`### Simulate (<N> seeds)` / `std/sim/world`):** Replaces those exact imports with a single-threaded discrete-event simulator:
  - **Virtual clock:** `(sleep_ms 60000)` advances simulated time in nanoseconds of wall time.
  - **Seeded task interleaving:** Ready futures are polled in a deterministic order driven by a 64-bit `xorshift64*` seed.
  - **Virtual network & fault injection:** Deterministically injects packet drops, latency jitter, partitions, reorderings, and timeouts while asserting Z3/spec invariants after every step.
  - **One-seed replay:** Any discovered race condition, deadlock, or invariant violation replays bit-for-bit identically from `--seed <N>` on any OS.

---

## 4. Higher-Level Business-Logic Specs (Z3 + DST Together)

As Terrane applications move up from low-level math and containers into real-world business logic (checkout pipelines, webhook processors, job schedulers), human-audited `.trn.v.md` specs combine **three complementary verification layers**:

1. **Capability Confinement (`## Permissions` & `## Dependencies`):** Physically prevents data exfiltration or ambient side effects (`Only: alloc, async, clock, http(api.stripe.com), db(orders)`).
2. **Domain & State-Machine Invariants (Z3-proved):** Proves algebraic and state-transition rules across every code path (`discount <= subtotal`, `total == subtotal - discount + tax >= 0`, bounded retry counts, valid status transitions).
3. **Virtualized World Scenarios & Multi-Seed Chaos Simulation (`### Simulate`):** Drives the real compiled `.wasm` against virtualized `clock`/`rng`/`http`/`db` capabilities under deterministic fault injection (503s, timeouts, packet drops, duplicate deliveries), giving AI agents an instant, deterministic, single-seed-reproducible feedback loop.

See `examples/snippets/telemetry_sim.trn.v.md` and `examples/snippets/retry_broker.trn.v.md` (verified across 200 multi-seed chaos runs via `### Simulate (50 seeds)`).
