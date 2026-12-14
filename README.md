# Terrane

**Terrane** is an experimental, agent-first systems programming language built for AI coding agents, verified by SMT contracts, and compiled directly to WebAssembly and bare-metal AOT native code—with an explicit roadmap toward **component-by-component self-hosting**.

Try the live in-browser WebAssembly compiler & playground at **[terrane.westness.cc](https://terrane.westness.cc)** (running Terrane's real 5-stage self-hosted compiler: `sexpr_lexer.wasm` → `sexpr_parser.wasm` → `ir_checker.wasm` → `smt_vcgen.wasm` → `wasm_emit.wasm` + live `z3.wasm` proofs directly in your browser with zero backend).

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like self-hosting WebAssembly components docking into a minimal capability host.

## Design Pillars

- **Canonical Prefix SSA/ANF IR (`terrane-ir`):** Zero operator-precedence ambiguity, zero whitespace sensitivity, and deterministic **BLAKE3 content-addressed hashing** for every function node in a queryable semantic DAG.
- **Explicit Ownership Modes, Regions & Capabilities (`terrane-check`):** No ambient authority, no hidden allocations, no implicit conversions. Functions declare explicit parameter modes (`val`, `mv`, `mut`, `ref`), arena regions (`@arena`), and capability effect rows (`(eff)`, `(eff io clock)`), with typed holes (`(hole ?name)`) and structured JSON diagnostics.
- **SMT Proof-Carrying Contracts (`terrane-smt`):** First-class preconditions (`req`), postconditions (`ens`), and inline assertions (`assert`) lowered to SMT-LIB2 and verified by **Z3**, returning machine-actionable **JSON counterexamples** on failure.
- **Direct Wasm Emission & Bare-Metal AOT Execution (`terrane-wasm`):** Compiles verified modules directly to validated `.wasm` binaries (zero GC, bump-allocated linear memory arenas), runs them inside an embedded **Wasmtime** deterministic sandbox with **instruction fuel profiling** and virtualized capabilities, and supports **Cranelift AOT precompilation** (`.cwasm`).
- **Human Spec Boundary & Verifier (`terrane-spec`):** Humans author and review **Executable Markdown (`.trn.md`)** boundary specs declaring capability permissions, `Given`/`Returns` contracts (enforced authoritatively against Z3 to prevent agent contract-cheating), Wasm/fuel/arena budgets, Markdown example tables, executable Mermaid diagrams, and simulation/fuzz sweeps—plus `.wit` world export.
- **Compiler-as-Oracle MCP Server (`terrane mcp`):** Exposes the content-addressed graph store, checker, Z3 prover, `.trn.md` verifier, Wasm emitter, and deterministic runner over **JSON-RPC 2.0 stdio MCP** so AI coding agents can patch, verify, prove, and benchmark Terrane modules directly.

## Quick Example

```lisp
(module ring_math
  (fn clamp_add
    (params (val a i64) (val b i64) (val max i64))
    (eff)
    (req (and (ge a 0) (ge b 0) (gt max 0) (le a max) (le b max)))
    (ens (and (ge result 0) (le result max)))
    (ret i64)
    (body
      (let sum (add a b))
      (if (gt sum max)
        (then (ret max))
        (else (ret sum))))))
```

## Quick Start

Requires Rust 1.97+ (edition 2024) and [`z3`](https://github.com/Z3Prover/z3) on `PATH` for `prove` (optional if only running `check`/`emit`/`run`).

```bash
# Type, ownership, region, and capability check (structured JSON with --json)
cargo run -- check examples/ring_math.trn

# Prove all req/ens/assert contracts with Z3 (returns counterexamples on failure)
cargo run -- prove examples/ring_math.trn

# Inspect content-addressed BLAKE3 semantic DAG
cargo run -- graph examples/ring_math.trn

# Compile to validated WebAssembly (.wasm) or Cranelift AOT (.cwasm)
cargo run -- emit examples/ring_math.trn -o /tmp/ring_math.wasm
cargo run -- emit examples/ring_math.trn -o /tmp/ring_math.cwasm --aot

# Execute deterministically in Wasmtime with fuel, UTF-8 stdout & capability trace
cargo run -- run examples/hello_world.trn --fn greet --args 3
cargo run -- run examples/telemetry_sim.trn --spec specs/telemetry_sim.trn.md --fn run_sim --args 12 --seed 42
cargo run -- run examples/ring_math.trn --fn clamp_add --args 7,8,10

# Verify a single module, a namespaced spec tree, or a capability-bounded Plate (meta-package)
cargo run -- verify specs/ring_math.trn.md examples/ring_math.trn
cargo run -- verify specs/std_demo.trn.md examples/std_demo.trn
cargo run -- verify specs/compiler compiler
cargo run -- plate inspect std
cargo run -- plate verify std

# Export a documented .wit world or Rustdoc-style static HTML API docs from .trn.md specs
cargo run -- wit specs/compiler/sexpr_lexer.trn.md
cargo run -- doc specs -o /tmp/terrane-api-docs

# Lex, parse, check, prove, emit & verify using Terrane's 8-pass self-hosted Wasm compiler!
cargo run -- lex compiler/sexpr_lexer.trn
cargo run -- parse compiler/sexpr_parser.trn
cargo run -- check --self-hosted compiler/ir_checker.trn
cargo run -- prove --self-hosted compiler/smt_vcgen.trn
cargo run -- emit --self-hosted examples/hello_world.trn -o /tmp/hello.wasm
cargo run -- verify --self-hosted specs/ring_math.trn.md examples/ring_math.trn

# Start the JSON-RPC 2.0 stdio MCP compiler oracle for coding agents
cargo run -- mcp
```

## Architecture

| Crate | Role |
| :--- | :--- |
| [`terrane-ir`](crates/terrane-ir) | Canonical S-expr SSA/ANF AST, parser, canonical printer, BLAKE3 content-addressed graph store |
| [`terrane-check`](crates/terrane-check) | Type, ownership mode (`val`/`mv`/`mut`/`ref`), region, and capability checker + typed holes |
| [`terrane-smt`](crates/terrane-smt) | SMT-LIB2 verification-condition generator + Z3 solver bridge with JSON counterexamples |
| [`terrane-wasm`](crates/terrane-wasm) | Direct `.wasm` binary encoder, `wasmparser` validation, embedded Wasmtime deterministic runner & AOT precompiler |
| [`terrane-spec`](crates/terrane-spec) | Executable Markdown (`.trn.md`) parser, Rustdoc-style HTML doc generator (`terrane doc`), documented `.wit` exporter, and full-stack capability/Z3/budget/scenario/Mermaid verifier |
| [`terrane-cli`](crates/terrane-cli) | `terrane` CLI (`check`, `prove`, `verify`, `doc`, `wit`, `plate`, `lex`, `parse`, `graph`, `emit`, `run`, `mcp`) |
| [`compiler/`](compiler) | Self-hosted 8-pass compiler written in Terrane itself (`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `smt_vcgen`, `wasm_emit`, `spec_parser`, `plate_linker`, `orchestrator` — 3,300+ Z3 proofs, Stage 2 == Stage 3 bit-exact fixed point!) |
| [`std/`](std) | Standard library **Plate** (`std` meta-plate bundling pure `std/core`, arena `std/alloc`, virtualized host plates `std/io`, `std/time`, `std/rand`, and `std/sim/world` — 15/15 terranes, 454/454 Z3 proofs) |

## Documentation

Full documentation lives in [`docs/`](docs/) and is automatically synced to the [GitHub Wiki](https://github.com/bradwestness/terrane/wiki).

## License

MIT — see [LICENSE](LICENSE).
