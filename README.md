# Terrane

**Terrane** is an experimental, agent-first, self-hosted systems programming language built for **agentic coding confidence**: humans author concise Executable Markdown specs (`.trn.md`), AI coding agents write canonical `.trn` implementations, and Z3 formal proofs + runtime export guards + deterministic WebAssembly verification give you the confidence to ship bare-metal code without line-by-line code review or LLM review loops.

Try the live in-browser WebAssembly compiler & playground at **[terrane.westness.cc](https://terrane.westness.cc)** (running Terrane's self-hosted `.wasm` compiler pipeline + live `z3.wasm` proofs directly in your browser with zero backend).

> In geology, a *terrane* is a distinct crustal fragment that accretes onto a continent along a fault boundary—much like self-hosting WebAssembly components docking into a minimal capability host.

## Five Pillars of Agentic Coding Confidence

Static type checking, linear ownership, capability confinement, and Z3 proofs already eliminate memory safety, data-race, and effect bugs inside `.trn`. Terrane closes every remaining verification gap mechanically:

1. **Runtime `(req ...)` Export Guards & Checked Allocations *(Live)*:** Exported Wasm functions validate `(req ...)` preconditions at runtime (zero overhead on Z3-proved internal calls), and `alloc` / `alloc_bytes` enforce a 64 MiB unsigned count guard before `i32.wrap_i64`.
2. **Overflow & `(_ BitVec 64)` Proof Mode *(Live)*:** Self-hosted `smt_vcgen.wasm` proves 64-bit signed overflow & 64 MiB `alloc` bounds (`checked` / `--overflow`) or exact WebAssembly two's-complement wrapping, truncating `bvsdiv`/`bvsrem`, and masked shifts in pure `(_ BitVec 64)` (`bv64`), configurable per CLI, MCP, `.trn.md` (`- Overflow:`), and monotonic `_plate.trn.md` ceilings.
3. **Loop Termination `(decreases ...)` & Extremal Budget Stress *(Live)*:** Pure integer `(decreases <expr>)` clauses prove total loop termination in Z3 (across bodies and `continue` in `int`, `checked`, and `bv64` modes), and `terrane verify` automatically synthesizes worst-case `Given` boundary tuples to verify `Fuel`/`Memory` ceilings at maximum scale.
4. **Structured `bytes`/Algebraic Fuzzing & Quantified Slice Contracts *(Live)*:** Multi-variable deterministic corpus/mutation generators (`bytes`, `ascii`, `buf`, `int`) with round-trip & differential `#### Property` rules (`decrypt(encrypt(s, k), k) == s`, `fast(s) == ref(s)`) plus contract-only `(forall ...)` Z3 slice invariants & postconditions backed by SMT-LIB2 Array theory (`select`/`store`) in `int`, `checked`, and `bv64` modes.
5. **Minimal Frozen Host Kernel & Typed WIT ABI *(In Progress)*:** All **11 / 11** compiler, spec, linking, verification, value/oracle, and docgen passes run self-hosted from bit-exact `Stage 2 == Stage 3` `.wasm` seeds (`286 KB`), shrinking the safe-Rust host toward a minimal Wasmtime + Z3 kernel with typed Component Model WIT bindings.

Read the full breakdown in the [Agentic Confidence wiki page](https://github.com/bradwestness/terrane/wiki/Agentic-Confidence).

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

Requires Rust 1.97+ (edition 2024) and [`z3`](https://github.com/Z3Prover/z3) on `PATH` for `prove`/`verify` (optional if only running `check`/`emit`/`run`).

```bash
# Standalone Plates: each Plate holds its human `.trn.md` specs + `_plate.trn.md` manifest,
# with verified agent `.trn` implementations hidden in a local `.trn/` subfolder!
# Verify a single spec, a Plate directory, the entire repo, or a capability-bounded Plate:
cargo run -- verify plates/examples/ring_math.trn.md
cargo run -- verify --self-hosted plates/examples/async_hedged_fetch.trn.md
cargo run -- verify plates/examples/std_demo.trn.md
cargo run -- verify plates/compiler
cargo run -- verify
cargo run -- plate inspect std
cargo run -- plate verify std

# Check, prove with Z3, compile to .wasm/.cwasm, and run — powered by Terrane's embedded
# 11-pass self-hosted WebAssembly compiler (plates/compiler/.trn/bootstrap/*.wasm) by default!
cargo run -- check plates/examples/.trn/ring_math.trn
cargo run -- prove plates/examples/.trn/async_hedged_fetch.trn
cargo run -- emit plates/examples/.trn/ring_math.trn -o /tmp/ring_math.wasm
cargo run -- emit plates/examples/.trn/ring_math.trn -o /tmp/ring_math.cwasm --aot
cargo run -- run plates/examples/.trn/hello_world.trn --fn greet --args 3
cargo run -- run plates/examples/.trn/ring_math.trn --fn clamp_add --args 7,8,10
cargo run -- run plates/examples/.trn/telemetry_sim.trn --spec plates/examples/telemetry_sim.trn.md --fn run_sim --args 12 --seed 42

# Verify bit-exact 3-stage self-hosted bootstrap across all 11 compiler passes
cargo run --release -- bootstrap --check

# Export a documented .wit world or Rustdoc-style static HTML API docs from `plates/`
cargo run -- wit plates/compiler/sexpr_lexer.trn.md
cargo run -- doc -o /tmp/terrane-api-docs

# Start the JSON-RPC 2.0 stdio MCP compiler oracle for coding agents
cargo run -- mcp
```

## Architecture

| Component | Role |
| :--- | :--- |
| [`plates/`](https://github.com/bradwestness/terrane/tree/main/plates) | Self-contained Terrane Plates (`plates/std/` — **20 / 20** stdlib modules, `855/855` Z3 proofs; `plates/compiler/` — **11 / 11** self-hosted compiler passes + `286 KB` bit-exact fixed-point seeds in `plates/compiler/.trn/bootstrap/`; `plates/examples/`). Human `.trn.md` specs & `_plate.trn.md` manifests sit at the top level; verified `.trn` implementations live in each Plate's hidden `.trn/` subfolder (`linguist-generated=true`) |
| [`terrane-ir`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-ir) | Lightweight signature metadata, canonical `SExpr` types/formatting, and BLAKE3 semantic graph store |
| [`terrane-smt`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-smt) | Minimal Z3 solver subprocess bridge with machine-readable JSON counterexamples |
| [`terrane-wasm`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-wasm) | Embedded fixed-point `.wasm` seeds, `wasmparser` validation, Cranelift AOT precompiler, and deterministic Wasmtime capability sandbox (`io`, `clock`, `rng`, `async`/`SimChan`, `fs`, `http`, `db`, `net`) |
| [`terrane-spec`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-spec) | Executable Markdown (`.trn.md`) verifier, Plate linker, `.wit` exporter, and static HTML API doc generator (`terrane doc`) |
| [`terrane-cli`](https://github.com/bradwestness/terrane/tree/main/crates/terrane-cli) | `terrane` CLI (`check`, `prove`, `verify`, `doc`, `wit`, `plate`, `bootstrap`, `emit`, `run`, `graph`, `mcp`) |

## Documentation

Full documentation lives in the [GitHub Wiki](https://github.com/bradwestness/terrane/wiki) (automatically synced from [`docs/`](https://github.com/bradwestness/terrane/tree/main/docs)) and generated API docs are published at [terrane.westness.cc/api/](https://terrane.westness.cc/api/).

## License

MIT — see [LICENSE](https://github.com/bradwestness/terrane/blob/main/LICENSE).
