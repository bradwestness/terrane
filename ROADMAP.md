# Roadmap

Forward-looking priorities for **Terrane** on the path to **post-Rust, turtles-all-the-way-down self-hosting**, mechanical zero-review-loop verification, executable capability-confined Plates, and native AOT execution. Completed work lives in [CHANGELOG.md](CHANGELOG.md).

## Now
1. **Pure HTML5 `std/html`, Pure HTTP `std/http/server` Upgrades, and Standalone `htmx` Extension Plate:**
   - Pure HTML5 `plates/std/html/` (`HtmlBuilder`, XSS-safe text/attribute escaping, `html_safe_href` rejecting `javascript:`/`vbscript:`/`data:` URIs, Z3-verified balanced tag nesting via `old(...)` framing)—zero framework lock-in inside `std`.
   - Pure HTTP `std/http/server` upgrades: `html_response` / `ok_html`, `application/x-www-form-urlencoded` `form_param` decoder, generic custom response headers (with CRLF-injection rejection) in the response envelope & `terrane serve`, and request header binding in `## Routes`.
   - Standalone `plates/htmx/` extension Plate (`htmx/attrs` + `htmx/http`) composing `std/html/builder::HtmlBuilder` and `std/http/server` via cross-plate `ns::Type` signatures and inherited `## Invariants`.
2. **Stateful `#### Scenario:` Fixtures & Compile-Time DI (`## Bindings`):**
   - Declarative `Given db[...]` / `Given http ...` / `Given fs[...]` setup and post-state assertions in `.trn.md` backed directly by the existing deterministic `SimDb`, `SimHttp`, and `SimFs` engines (zero mock classes or glue code).
   - Spec-only Interface Plates (`## Bindings`) allowing high-level feature Plates to depend on contract-only `.trn.md` interfaces (e.g., `payments/gateway`) verified modularly by Z3, with concrete implementations wired in the top-level `_plate.trn.md` (`payments/gateway = payments/stripe`) at link/component-composition time.
   - Extend `plates/orders_api/` with a pluggable `payments/gateway` Interface Plate + stateful `#### Scenario:` fixtures so business-rule specs read like pure feature specifications.

## Next
- **OpenAPI 3.1 & JSON Schema Export (`terrane openapi`):** Extend `plates/compiler/doc_emit` so capability-confined `## Routes` + `std/json` HTTP API Plates automatically emit OpenAPI 3.1 + JSON Schema artifacts alongside Rustdoc HTML (`terrane doc`) and `.wit` interfaces.
- **Open Verified-Markdown Spec Standard (Core + Extension Profiles):** Extract the language-agnostic `.trn.md` format (WIT-aligned types, `## Permissions`, `## Dependencies`, `## Topology`, `## Invariants`, `## Behavior`, Markdown tables, Mermaid FSM/sequence diagrams, `#### Fuzz`, and stateful `#### Scenario:` fixtures) into a standalone versioned open standard with three conformance levels (L1: executable examples/diagrams/docs, L2: fuzz/chaos/runtime contracts, L3: formal SMT proofs & capability confinement) and a portable `spec_parser.wasm` reference parser—keeping Wasm/Terrane directives (`## Limits`: `Wasm size`, `Memory`, `Fuel`, `Overflow`) and `## Routes` as clean opt-in extension profiles.
- **Release-Mode Performance & Native-Class Codegen:**
  - **Debug vs. Release build/run modes (`--release`):** Keep per-instruction fuel metering ON in verify/debug/DST modes (for exact `- Fuel:` budgets), and turn fuel OFF in `--release` AOT builds (`OptLevel::Speed`, with optional Wasmtime epoch interruption for low-overhead runaway protection).
  - **Self-hosted IR optimizer pass:** Inline small pure helpers, hoist packed `(ptr << 32) | len` handle base pointers out of loops, and constant-fold pure expressions.
  - **Optional LLVM IR / Wasm SIMD128 backend:** Emit LLVM IR (annotated with Z3-proved `inbounds`, `nsw`, and `noalias` metadata) or Wasm SIMD128 from Terrane's SSA/ANF IR to match `rustc -O3` auto-vectorization on CPU-bound kernels.
- **Plate Component-Model Composition, Typed WIT ABI & OCI Distribution:** Compose pre-verified standalone `.trn.md` + `.wasm` Component Plates (replacing custom binary TLV host bridges with typed WIT bindings, zero diamond-dependency conflicts, polyglot WIT interop) and fetch BLAKE3-pinned Plates from standard OCI registries (`ghcr.io` / `wkg`), plus an optional zero-install WASI `z3.wasm` solver fallback (`--z3 wasm`).

## Later
- **Zero-Rust Native Self-Hosting (`plates/compiler/native_emit.trn` + `std/sys`):** Emit standalone native x86-64/ARM64 ELF/Mach-O binaries directly from verified `.trn` with minimal inline OS syscall wrappers (`std/sys`), compiling `plates/cli/` into a native `terrane` executable and retiring `Cargo.toml` / `crates/` completely (leaving only the minimal fixed-point bootstrap seed and pluggable Z3/SMT solver capability).
- **Grammar-Constrained Decoding & RL Oracle Harness:** Export CFG/BNF grammar masks and fast batch verification rewards for training agent models directly against the Terrane compiler oracle.
