# CLI Reference

Complete reference for the `terrane` command-line toolchain.

Terrane ships as five capability-scoped native binaries behind the `terrane` entrypoint:

| Binary | Responsibility |
| :--- | :--- |
| `terrane` | Thin CLI argument parser and command dispatcher (zero compiler, SMT, or network authority) |
| `terrane-verify` | Static checker, Z3 prover, VerifiedMark linter, spec verifier, test runner, `oracle` grammar/RL evaluator, and doc/WIT/OpenAPI emitters |
| `terrane-build` | WebAssembly/Component compiler, Wasm runtime, Streaming AOT, 4-platform native executable codegen, and native CPU/allocation profiler (`profile`, `--profile`) |
| `terrane-net` | Hot-reload dev watcher (`dev`), external dependency fetcher (`fetch`), HTTP server (`serve`), OCI Plate registry (`plate pull`/`push`), and `upgrade` |
| `terrane-mcp` | JSON-RPC 2.0 stdio MCP compiler oracle (`mcp`), Language Server Protocol server (`lsp`), Verified Boundary Codegen (`gen`), and `doc`/`init`/`openapi`/`wit`/`std list`/`plate inspect` |

## Global Options

```text
Usage: terrane <COMMAND> [OPTIONS]

  -h, --help      Print help and exit 0
  -V, --version   Print toolchain version and exit 0
```

## Exit Codes

| Code | Meaning |
| :--- | :--- |
| `0` | Success (all checks, proofs, tests, or build steps passed) |
| `1` | Verification, proof, test, compilation, or runtime failure |
| `2` | Invalid CLI usage, unknown flag, or missing required argument |

---

## Project & Discovery

### `terrane init [name]`

Scaffold a new capability-confined Terrane project (includes `_plate.trn.v.md`, `main.trn.v.md`, `.trn/main.trn`, `.mcp.json`, `AGENTS.md`, `.gitattributes`, `.vscode/settings.json`, and CI workflow).

| Flag | Description |
| :--- | :--- |
| `--lib` | Scaffold a reusable library Plate instead of an executable entrypoint |
| `--workspace` | Scaffold a multi-Plate workspace (`plates/` layout) |
| `--web`, `--pave` | Scaffold a full-stack Pave HATEOAS web application (`views/`, `assets/`, `/healthz`+`/readyz`+`/metrics`, `tests/app_suite.trn.v.md`, and bundled `.agents/skills/pave-architect/SKILL.md`) |
| `--desktop` | Scaffold a cross-platform Pave Desktop tray + WebView app (`## App`, `core`, compile-time `views/*.html`, `main` on `ffi/pave_desktop/app`, and `tests/app_suite.trn.v.md`) |
| `--mobile` | Scaffold a cross-platform Pave Mobile app targeting Android (in-process 16 KB ELF64 JNI `.so` + `EncryptedSharedPreferences`) and iOS (`XCFramework` + `WKWebView`) on `ffi/pave_mobile/app` |
| `--api` | Scaffold a zero-alloc JSON REST API (`ext/http/app`, `ext/pave/{app,ops}`, RFC 9457 `problem+json`, `tests/app_suite.trn.v.md`, and bundled `.agents/skills/pave-architect/SKILL.md`) |
| `--weir` | Scaffold a complete **Weir** stocks-and-flows app (`topology.md`, `rules/`, `demo`/`simulate`/`monitor` with OTel `/metrics` & `/api/traces`, `tests/`, and bundled `.agents/skills/weir-architect/SKILL.md`) |
| `--force` | Overwrite existing files in the target directory |
| `--json` | Emit machine-readable JSON output |

### `terrane gen <db|client|schema|weir|docker|--check> ...`

Generate deterministic, Z3-verified boundary Plates (`_plate.trn.v.md`, `types`, `repo`/`client`, offline `mock`, Weir `topology`/`stocks`, and BLAKE3 drift lockfile `gen.lock`) from external schemas or Mermaid Weir topologies—or generate production `FROM scratch` `Dockerfile`, `.dockerignore`, and auto-wired `compose.yaml` files—via the `cli/gen` codegen substrate, or fail closed on drift in CI.

```text
terrane gen db <schema.md> [--dialect sqlite|postgres|mysql|mssql] [--name <plate>] [-o <dir>] [--json]
terrane gen client --openapi <spec.json> [--name <plate>] [-o <dir>] [--json]
terrane gen client --proto <file.proto> [--name <plate>] [-o <dir>] [--json]
terrane gen client --graphql <file.graphql> [--name <plate>] [-o <dir>] [--json]
terrane gen schema <file.json|.avsc|.xsd|.wsdl> [--name <plate>] [-o <dir>] [--json]
terrane gen weir <topology.md> [--name <plate>] [-o <dir>] [--check] [--json]
terrane gen docker [plate_dir] [--services <csv>] [--port <n>] [--name <app>] [-o <dir>] [--json]
terrane gen --check <dir> [schema_file] [--json]
```

| Flag | Description |
| :--- | :--- |
| `--dialect <name>` | Target SQL dialect for `gen db`: `sqlite` (default), `postgres`, `mysql`, or `mssql` |
| `--openapi <spec.json>` | OpenAPI 3.0/3.1 JSON specification input for `gen client` (lowers `x-kubernetes-validations` CEL rules) |
| `--proto <file.proto>` | Protobuf v3 / gRPC `.proto` input for `gen client` (emits `std/proto` wire codecs, gRPC framing, and lowers `buf.validate` CEL rules) |
| `--graphql <file.graphql>` | GraphQL SDL + executable operations input for `gen client` (emits typed JSON request builders) |
| `--services <csv>` | Explicit comma-separated backing services for `gen docker` (`postgres,redis,kafka,servicebus,mysql,mongo,nats,rabbitmq,s3,otel,http,tls`), merged with auto-detected Plate dependencies |
| `--port <n>` | Exposed HTTP port for `gen docker` (auto-detected as `8080` for HTTP/Pave/Weir Plates; `0` omits `EXPOSE`) |
| `--name <plate>` | Override the generated Plate/app identifier (defaults to sanitized input filename/directory stem) |
| `-o, --out <dir>` | Output Plate directory (defaults to `plates/<name>`) |
| `--check` | Verify `<dir>/gen.lock` against live disk files and input schema BLAKE3 digest (exits `1` on drift) |
| `--json` | Emit structured JSON status output |

### `terrane std list [filter]`

Browse verified `plates/std/` modules, exported signatures, and required capability effects.

| Flag | Description |
| :--- | :--- |
| `--plates-dir <dir>` | Override the Plate search root (alias: `--specs-dir`; also honored via `TERRANE_PLATES_DIR` across `verify`, `test`, `build`, `run`, `bundle`, `install`, and `std list`) |
| `--json` | Emit structured JSON catalog |

---

## Verification & Testing

### `terrane verify [spec] [file]`

Run the full VerifiedMark Core `0.5` boundary pipeline: static check, capability confinement, export signatures, spec-strength gates (no silent prose, `- Unchecked:`, balanced `bool`), anti-cheat Z3 contract proofs (`forall`/`exists`/`count`/`permutation`), `.wasm` size/memory/fuel budgets, deterministic example tables, seeded fuzz properties, executable Mermaid diagrams, and Stage 10 `vacuity` trivial-stub refutation. Defaults to verifying the current directory (`.`) when no path is passed.

| Flag | Description |
| :--- | :--- |
| `--z3 <path\|wasm>` | Path to a `z3` binary, `z3.wasm`, or `wasm` to force in-process Wasm Z3 |
| `--smt-mode <mode>` | SMT integer model: `unbounded`, `checked`, or `bv` |
| `--overflow` | Enable checked integer overflow verification |
| `--no-cache` | Bypass `.terrane/cache/proofs/` BLAKE3 proof cache |
| `--seed <N>` | Override the deterministic fuzz/simulation seed |
| `-j, --jobs <N>` | Parallel verification worker count using atomic work-stealing OS threads (default: auto-detected host CPU cores, clamped `1..=16`) |
| `--attestations <path>` | Write signed/hashed verification attestation output |
| `--emit-proof <path>` | Emit a deterministic, self-contained JSON Z3 proof certificate (`terrane-proof-cert/0.1`) containing every obligation's SMT-LIB2 script, BLAKE3 hashes, manifest digest, and Z3 `(proof ...)` derivation tree |
| `--check-proof <path>` | Independently verify a proof certificate (validates schema, BLAKE3 digests, `(proof ...)` refutation syntax, optional on-disk `[spec]` binding, and replays every obligation through Z3 with `:produce-proofs true`) |
| `--validate-opt` | Run Alive2-style Z3 `QF_BV` 64-bit bitvector translation validation proving `compiler/ir_opt` preserves pre-optimization semantics on all eligible pure functions plus shared `x64_isa`/`a64_isa` lowering identities |
| `--self-hosted` | Force execution via the self-hosted `.wasm` compiler passes |
| `--json` | Emit VerifiedMark Report `0.5` JSON evidence (with `summary.stub_checks` and `summary.unchecked_exports`) |

### `terrane test [path]`

Discover and run Plate test suites under `tests/*.trn.v.md` (supports both pure specs and native integration suites declared under `## Tests`).

| Flag | Description |
| :--- | :--- |
| `--filter <substr>` | Run only test suites whose path or name matches `<substr>` |
| `--seed <N>` | Deterministic seed for property and simulation tests |
| `--z3 <path\|wasm>` | Custom Z3 solver binary or Wasm module |
| `--no-cache` | Bypass proof cache |
| `--plates-dir <dir>` | Override the Plate search root (alias: `--specs-dir`; also honored via `TERRANE_PLATES_DIR` across `verify`, `test`, `build`, `run`, `bundle`, `install`, and `std list`) |
| `--attestations <path>` | Write test attestation evidence |
| `-j, --jobs <N>` | Parallel test worker count using atomic work-stealing OS threads (default: auto-detected host CPU cores, clamped `1..=16`) |
| `--json` | Emit machine-readable JSON test report |

### `terrane lint [path...]`

Lint VerifiedMark `.trn.v.md` and `_plate.trn.v.md` specs using the portable `spec_parser.wasm` linter (checks syntax, capability syntax, contract grammar, and profile rules without compiling `.trn` bodies).

| Flag | Description |
| :--- | :--- |
| `--profile <core\|wasm>` | VerifiedMark profile (`core` for `verifiedmark-core/0.5`, `wasm` for `verifiedmark-wasm/0.5`) |
| `--json` | Emit structured JSON diagnostics |

### `terrane check <file>`

Run static type, ownership (`val`/`mv`/`mut`/`ref`), arena-region, and capability effect checks on a `.trn` file.

| Flag | Description |
| :--- | :--- |
| `--self-hosted` | Force self-hosted `.wasm` checker pass |
| `--json` | Emit structured JSON diagnostics (including typed-hole contexts) |

### `terrane prove <file>`

Run Z3 SMT verification directly on a `.trn` file (preconditions, postconditions, loop invariants, termination measures, slice bounds, and division safety).

| Flag | Description |
| :--- | :--- |
| `--fn <name>` | Prove only a single named function |
| `--smt-mode <mode>` | SMT integer model: `unbounded`, `checked`, or `bv` |
| `--overflow` | Require overflow-freedom proof obligations |
| `--z3 <path\|wasm>` | Custom Z3 solver binary or Wasm module |
| `--emit-proof <path>` | Emit a deterministic JSON Z3 proof certificate (`terrane-proof-cert/0.1`) for all proved obligations (respects `--fn`) |
| `--validate-opt` | Run Alive2-style Z3 `QF_BV` translation validation on `compiler/ir_opt` (or directly compare an explicit `<pre.trn> <post.trn>` pair) plus shared `x64_isa`/`a64_isa` lowering identities |
| `--no-cache` | Bypass `.terrane/cache/proofs/` BLAKE3 cache |
| `-j, --jobs <N>` | Parallel prover worker count |
| `--self-hosted` | Force self-hosted `.wasm` VC generator |
| `--json` | Emit per-obligation verdicts and concrete JSON counterexamples |

---

## Running & Building

### `terrane run [target] [-- <args...>]`

Run an executable Plate directory, a `.trn` file export, or any Core Wasm 1.0, WASI Preview 1, or WebAssembly Component `.wasm` file. Arguments after `--` are passed to the program. Plate and `.trn` targets are verified/proved automatically before execution unless `--no-verify` is passed.

| Flag | Description |
| :--- | :--- |
| `--no-verify` | Explicitly opt out of default pre-run verification/proof |
| `--aot` | Compile and execute via the Streaming Near-Native Wasm-to-Native AOT engine |
| `--release` | Enable LLVM-assisted / optimized native codegen when available |
| `--fn <name>` | Invoke a specific exported function instead of `main` |
| `--args <a,b,...>` | Comma-separated integer/string arguments for `--fn` |
| `--spec <file>` | Attach a `.trn.v.md` capability spec when running a standalone `.trn` file |
| `--fs-root <dir>` | Mount `<dir>` as the capability-confined filesystem sandbox root |
| `--fs-read-only` | Restrict the mounted `--fs-root` sandbox to read-only access |
| `--seed <N>` | Deterministic seed for virtualized `rng` / async scheduling |
| `--fuel <N>` | Override maximum execution fuel budget |
| `--json` | Emit structured execution result JSON |

### `terrane dev [target] [-- <args...>]`

Watch a Plate's `.trn.v.md`, `.trn`, `topology.md`, `rules/`, `views/`, `assets/`, and `wasm/` files, rebuild natively on save, and restart the process automatically. When `topology.md` is present, `terrane dev` validates the Weir Mermaid topology via `terrane gen weir` (and auto-regenerates `gen.lock`-managed Weir plates in-place) before rebuilding, keeping the previous live server running on validation or build errors. Integrates with `ext/pave/dev` (`/__dev/boot`) for browser live reload.

| Flag | Description |
| :--- | :--- |
| `--compose` | Start backing services from `compose.yaml` (skipping `app`) via Docker/Podman, rewrite container hostnames to `127.0.0.1`, and inject env vars into the live hot-reloading process |
| `--compose-file <path>` | Explicit `compose.yaml` / `docker-compose.yml` path (implies `--compose`) |
| `--compose-down` | Stop backing compose services when `terrane dev` exits cleanly |
| `--interval <ms>` | File watcher polling interval in milliseconds |
| `--verify` | Re-run Z3 verification before restarting on each change |
| `--no-cache` | Bypass build and proof caches |
| `--max-reloads <N>` | Stop after `N` reload cycles (useful in CI/scripts) |

### `terrane serve [target]`

Build and serve a capability-confined HTTP API Plate (including declarative `## Routes` Plates) directly.

| Flag | Description |
| :--- | :--- |
| `--host <addr>` | Bind address (default: `127.0.0.1`) |
| `--port <port>` | TCP port (default: `8080`) |
| `--verify` | Verify all contracts in Z3 before starting the server |
| `--release` | Build with optimized native codegen |
| `--fs-root <dir>` | Sandboxed filesystem root |
| `--fs-read-only` | Read-only filesystem sandbox |
| `--z3 <path\|wasm>` | Custom Z3 solver when `--verify` is enabled |

### `terrane build [target] [-o <out>]`

Compile an executable Plate (or pre-built `.wasm` / Component `.wasm`) into a Core Wasm 1.0/2.0 module, a WebAssembly Component, or a standalone native executable. Pass `--all [dir]` to discover every Plate under `[dir]` (default `.`), schedule workspace dependency waves topologically, and build all executable Plates in parallel across `-j <N>` worker processes inside `terrane-build`. Native builds (`--native` / `--target`) automatically run `terrane verify` before code generation unless `--no-verify` is explicitly passed.

| Flag | Description |
| :--- | :--- |
| `--all` | Discover all Plates under `[target]` (default `.`) and build them in dependency-ordered parallel waves into `-o <out_dir>` (default `.terrane/out`) |
| `-j, --jobs <N>` | Parallel worker count for `--all` builds (`1..=16`, default `4`) |
| `-o, --out <path>` | Output binary, `.wasm` path, or output directory when `--all` is set |
| `--native` | Emit a standalone zero-dependency native executable (verifies spec/contracts by default) |
| `--target <triple>` | Cross-compile target (implies `--native`): `linux-x86_64`, `linux-arm64`, `macos-arm64`, `windows-x86_64`, or `llvm` / `llvm-ir` to emit LLVM 18+ IR (full LLVM triples also accepted) |
| `--component` | Emit a WebAssembly Component (`.component.wasm`) |
| `--aot` | Force Wasm-to-Native Streaming AOT lowering |
| `--release` | Enable optimized native codegen |
| `--profile` | Instrument native executable with `SIGPROF` CPU stack sampling and exact `__rt_alloc_zero` arena allocation tracking (Linux `x86_64`/`arm64` and macOS `arm64`; zero overhead when omitted) |
| `--verify` | Run full Z3 spec verification before emitting |
| `--no-verify` | Explicitly opt out of default pre-build verification on `--native` / `--target` builds |
| `--z3 <path\|wasm>` | Custom Z3 solver for `--verify` |
| `--no-cache` | Bypass `.terrane/cache/` object cache |
| `--json` | Emit structured build summary JSON |

### `terrane clean`

Remove regenerable cache and build output files under `.terrane/cache/` (`proofs`, `artifacts`, `trno`, `aot`) and `.terrane/out/` while preserving `.terrane/bootstrap/bin` and `.terrane/spec-strength-baseline.txt`. Terrane also bounds `.terrane/cache/` automatically on every build/verify (256 fixed `.idx` proof shards capped at `16 MiB` total, `128` artifact entries, `512` `.trno` objects, and `64` AOT binaries).

| Flag | Description |
| :--- | :--- |
| `--all` | Also remove intermediate bootstrap stage artifacts (`.terrane/bootstrap/stage0..3`) and `.terrane/tmp_dbg` |
| `--json` | Emit structured JSON cleanup summary (`{"ok":true,"removed_files":N,"all":...}`) |

### `terrane emit <file> -o <out>`

Low-level single-module compiler emitting `.wasm`, Component `.wasm`, or a native executable directly from a `.trn` or `.trn.v.md` file. Native emission (`--native` / `--target`) verifies by default unless `--no-verify` is passed.

| Flag | Description |
| :--- | :--- |
| `-o, --out <path>` | Output path *(required)* |
| `--native` | Emit a native executable (verifies by default) |
| `--target <triple>` | Cross-compilation target (`linux-x86_64`, `linux-arm64`, `macos-arm64`, `windows-x86_64`, or `llvm` / `llvm-ir`) |
| `--component` | Emit a WebAssembly Component |
| `--aot` | Emit via Streaming Wasm AOT |
| `--release` | Optimized native codegen |
| `--profile` | Emit instrumented native executable with `SIGPROF` CPU stack sampling and arena allocation tracking (Linux `x86_64`/`arm64`, macOS `arm64`) |
| `--spec <file>` | Attach a `.trn.v.md` boundary spec |
| `--no-verify` | Explicitly opt out of default pre-emit verification on `--native` / `--target` |
| `--no-cache` | Bypass build cache |
| `--self-hosted` | Force self-hosted `.wasm` emitter pass |

### `terrane profile [target] [-- <args...>]`

Build and run a Plate or `.trn` module with zero-dependency native profiling enabled, then print CPU hotspots (self% and inclusive% via multi-thread-safe `SIGPROF` frame-pointer unwinding) and exact arena allocator attribution (bytes, allocation count, and average size per caller via `__rt_alloc_zero`), with optional FlameGraph folded stacks and interactive SVG flamegraph generation. Supported on Linux (`x86_64`, `arm64`) and macOS (`arm64`).

Every standard native build also emits OS-native symbol tables and source line metadata by default (ELF64 `.symtab`/`.strtab` plus **DWARF v4** `.debug_abbrev`/`.debug_info`/`.debug_line` on Linux, Mach-O `LC_SYMTAB` inside signed `__LINKEDIT` on Apple Silicon, and embedded `TRNSYMT1`+`TRNLINE1` across Linux, macOS, and Windows) with zero runtime overhead, so external profilers and debuggers (`perf`, `nm`, `readelf`, `addr2line`, `gdb`, `sample`, Instruments) and `terrane symbolize` resolve Terrane functions and `file:line` locations out of the box.

```text
terrane profile examples/greeter
terrane profile benchmarks/web_frameworks --hz 2000 --top 25 --svg flame.svg -- --workers 4
terrane build benchmarks/httparena --native --profile -o /tmp/httparena-prof
```

| Flag | Description |
| :--- | :--- |
| `--hz <N>` | `SIGPROF` sampling frequency in Hz (`50..=10000`, default: `2000`) |
| `--top <N>` | Number of top CPU and allocation rows to print (`1..=100`, default: `20`) |
| `--folded <path>` | Write FlameGraph-compatible `fn1;fn2;fn3 <count>` folded stack counts to `<path>` |
| `--svg <path>` | Generate a self-contained interactive SVG flamegraph at `<path>` |
| `--no-verify` | Explicitly opt out of default pre-build verification |
| `--no-cache` | Bypass `.terrane/cache/` object cache |
| `--json` | Emit structured JSON profile summary (`cpu` and `alloc` arrays) |

### `terrane coverage [path]`

Measure **`.trn.v.md` specification coverage** (exported functions backed by formal Z3 contracts, concrete examples, or property/fuzz suites vs. `- Unchecked:`) alongside **`.trn` AST branch coverage** (`if`/`elif`/`select`/`while`/`switch`/`match` decision outcomes, excluding ghost verification clauses). By default, runs each spec's `.trn.v.md` scenarios with lightweight native branch-probe instrumentation (`cov.sel` / `cov.hit`) to report exact dynamic branch hits and pinpointed uncovered `file:line fn (kind)` sites, or pass `--static` for an instant static inventory across an entire workspace.

```text
terrane coverage plates/std/core/slice.trn.v.md
terrane coverage plates/std/core --format lcov -o coverage.info
terrane coverage plates/ext/servicebus --static --json
terrane coverage plates/std/core --min-spec 100 --min-branch 75
```

| Flag | Description |
| :--- | :--- |
| `--static` | Compute instant static spec & AST branch inventory without running scenario harnesses |
| `--format <fmt>` | Output format: `text` (default), `json`, or standard `lcov` (`BRDA`/`BRF`/`BRH`) |
| `--json` | Shorthand for `--format json` |
| `-o, --out <path>` | Write coverage report (`text`, `json`, or `lcov.info`) to `<path>` |
| `--min-spec <0..100>` | CI gate: exit `1` if overall `.trn.v.md` spec coverage % is below `<N>` |
| `--min-branch <0..100>` | CI gate: exit `1` if overall branch coverage % is below `<N>` |
| `--no-cache` | Bypass `.terrane/cache/` |

### `terrane symbolize <binary> [addr...]`

Symbolicate native Terrane crash backtraces, `fn (+0xNN)` frames, or raw hex PCs (`0x...`, `+0x...`) across **ELF64** (Linux `x86_64`/`arm64`), **Mach-O 64** (macOS `arm64`), and **PE32+** (Windows `x86_64`) executables using embedded `TRNSYMT1` + `TRNLINE1` tables—requiring zero external tools (`addr2line`, `atos`, or `dbghelp.dll`). Linux ELF64 binaries also emit non-alloc DWARF v4 sections (`.debug_abbrev`, `.debug_info`, `.debug_line`) compatible with GNU `addr2line`, `readelf --debug-dump=decodedline`, `llvm-symbolizer`, and `gdb`.

```text
terrane symbolize ./my_service --list
terrane symbolize ./my_service 0x4012a8 main+0x14 --json
terrane symbolize ./my_service --trace production-crash.log
terrane symbolize ./my_service --trace crash.log --base 0x100001000 -o resolved.txt
```

| Flag | Description |
| :--- | :--- |
| `--trace <path>` | Annotate a multi-line crash log or Terrane backtrace file with `file:line` locations |
| `--base <hex>` | Override the executable `.text` base virtual address (e.g. for PIE/ASLR slides) |
| `--list` | List container format, base address, symbol/line counts, and all function `file:line` entries |
| `-o, --out <path>` | Write symbolicated output to `<path>` instead of stdout |
| `--json` | Emit structured JSON (`format`, `base`, `symbols`, `line_entries`, `frames` / `functions`) |

---

## Specs, Diagrams & Artifacts

### `terrane wit <spec>`

Export a `.trn.v.md` boundary specification as a WebAssembly Component `.wit` world.

### `terrane openapi [target]`

Generate an **OpenAPI 3.1 + JSON Schema** specification from a Plate or `.trn.v.md` declaring `## Routes`.

| Flag | Description |
| :--- | :--- |
| `-o, --out <path>` | Write JSON to `<path>` instead of stdout |

### `terrane doc [dir] -o <out>`

Generate searchable static HTML API documentation from all `.trn.v.md` specifications under `[dir]`.

| Flag | Description |
| :--- | :--- |
| `-o, --out <dir>` | Output HTML directory *(required)* |
| `--logo <path>` | Custom SVG/image logo to embed in the docs header |
| `--json` | Emit structured JSON generation summary |

### `terrane graph <file>`

Print the BLAKE3 content-addressed semantic DAG (module hashes, per-function hashes, effects, and call edges).

| Flag | Description |
| :--- | :--- |
| `--json` | Emit the graph as JSON |

---

## Plates, Registry & Toolchain

### `terrane fetch [target]`

Fetch, BLAKE3-verify, and lock external Plates (`.tar` / `.tar.gz` GitHub Releases or `oci://` OCI Distribution v1.1 artifacts declared via `from:` in `## Dependencies`) and remote polyglot `.wasm` Components (declared in `## Wasm`) into `.terrane/vendor/` with monotonic capability attenuation and a deterministic `terrane.lock` lockfile.

| Flag | Description |
| :--- | :--- |
| `--frozen` | Require every declared external dependency to already be pinned in `terrane.lock` (CI mode) |
| `--check` | Offline integrity verification of `.terrane/vendor/` against `terrane.lock` with zero network I/O |
| `--lockfile <path>` | Override the lockfile path (default: `terrane.lock`) |
| `--json` | Emit structured JSON fetch/verification report |

### `terrane outdated [target]`

Inspect every `ext/*`, `ffi/*`, and remote OCI Plate used by `[target]`, compare its resolved local BLAKE3 Merkle root against the compatibility track head (`:v1`), flag security advisories, and report whether `## Permissions` stayed unchanged or widened.

| Flag | Description |
| :--- | :--- |
| `--index <url-or-file>` | Override the Plate index URL or local JSON path (default: `TERRANE_PLATES_INDEX_URL` / `https://terrane.westness.cc/plates/index.json`) |
| `--advisories <url-or-file>` | Override the OSV advisory index URL or local JSON path (`--db` alias) |
| `--offline` | Disable network fetches (uses local `--index` / `--advisories` files only) |
| `--lockfile <path>` | Override the lockfile path (default: `terrane.lock`) |
| `--plates-dir <dir>` | Override Plates search root |
| `--json` | Emit structured JSON status report |

### `terrane update [plate]`

Pull the latest compatible BLAKE3-verified digest for `[plate]` (or all outdated tracked Plates) into `.terrane/vendor/plates/` and update `terrane.lock`—overriding bundled toolchain `ext/*`/`ffi/*` copies without upgrading `terrane`. Refuses updates that silently widen `## Permissions` unless `--allow-cap-change` is passed.

| Flag | Description |
| :--- | :--- |
| `--dir <path>` | Workspace/Plate directory to scan when updating dependencies |
| `--index <url-or-file>` | Override the Plate index URL or local JSON path |
| `--allow-cap-change` | Explicitly allow an update that adds new capabilities to `## Permissions` |
| `--dry-run` | Report planned updates without modifying `.terrane/vendor/` or `terrane.lock` |
| `--lockfile <path>` | Override the lockfile path (default: `terrane.lock`) |
| `--json` | Emit structured JSON update report |

### `terrane audit [target]`

Compute the canonical `terrane-plate-v1` BLAKE3 Merkle root of every resolved Plate used by `[target]` (both vendored in `.terrane/vendor/` and bundled inside the toolchain) and match against Terrane's OSV-compatible security advisory index. Exits `0` when clean or `1` when any unpatched advisory matches.

| Flag | Description |
| :--- | :--- |
| `--db <url-or-file>` | Override the advisory database URL or local JSON file (`--advisories` alias; default: `TERRANE_ADVISORIES_URL` / `https://terrane.westness.cc/advisories/index.json`) |
| `--offline` | Air-gapped mode (requires local `--db <file>`) |
| `--plates-dir <dir>` | Override Plates search root |
| `--json` | Emit structured JSON vulnerability report |

### `terrane plate <subcommand>`

Inspect, verify, compose, and distribute capability-bounded Plates via OCI registries:

| Subcommand | Purpose & Key Flags |
| :--- | :--- |
| `plate inspect <name>` | Print Plate permissions, limits, includes, and BLAKE3 Merkle hash (`--plates-dir`, `--json`) |
| `plate verify <name>` | Verify a Plate and its dependency ceilings (`--plates-dir`, `--z3`, `--no-cache`, `-j/--jobs`, `--json`) |
| `plate compose <target>` | Compose a WebAssembly Component with explicit `--dep <name=path>` bindings (`-o/--out`, `--json`) |
| `plate pull <ref>` | Pull a content-addressed Plate artifact from an OCI registry (`-o/--out`, `--hash <blake3>`, `--json`) |
| `plate push <ref>` | Push a verified Plate (`--component`), or a daemonless `FROM scratch` OCI container image (`--image`, `--target oci\|oci-amd64\|oci-arm64\|oci-multi`, `--port <n>`, `--json`) |

### `terrane upgrade`

Check for, install, pin, or atomically roll back the self-hosted `~/.terrane/` toolchain.

| Flag | Description |
| :--- | :--- |
| `--check` | Check whether a newer GitHub Release is available without modifying disk |
| `--version <ver>` | Install a specific version (e.g. `0.9.0`) |
| `--rollback` | Atomically switch `~/.terrane/current` back to the previous installed version |
| `--source <url>` | Override the release base URL (useful for air-gapped mirrors) |
| `--json` | Emit structured JSON status |

---

## AI Agent Oracle & Compiler Internals

### `terrane mcp`

Start the JSON-RPC 2.0 stdio **Model Context Protocol (MCP)** compiler oracle server exposing 9 verification, graph, and catalog tools. See [[MCP Compiler Oracle|MCP-Oracle]] for editor and agent setup.

### `terrane lsp`

Start the interactive stdio **Language Server Protocol (LSP)** server (`Content-Length:` JSON-RPC 2.0 framing) for VS Code, Neovim, Helix, Zed, and other LSP-compatible editors. Provides:

- **Live Diagnostics (`textDocument/publishDiagnostics`):** Real-time error checking on open, edit, and save for `.trn.v.md` VerifiedMark specs, `.trn` modules (`sexpr_lexer`, `sexpr_parser`, `ir_checker`), and Pave `views/*` templates (`cli/plate/view_synth`).
- **VerifiedMark Contract Hover (`textDocument/hover`):** Hovering any function/symbol in `.trn` (including cross-plate `alias::fn` imports) or `.trn.v.md` displays its signature, docstring, `Given`/`Returns` contracts, `## Permissions`, and `## Limits`; hovering `@asset(...)`, `@svg(...)`, or `{{ param }}` in Pave views shows asset resolution and `@params` types.
- **Go-to-Definition (`textDocument/definition`) & Document Symbols (`textDocument/documentSymbol`):** Jump across `.trn` ↔ `.trn.v.md` ↔ imported `std/`/`ext/` Plates and from Pave `views/*.html` `@asset`/`@svg` tags directly to `assets/*`.

### `terrane oracle <subcommand>`

Grammar-constrained decoding exporter and parallel JSONL Reinforcement Learning (RL) verification oracle backed by `terrane-verify`'s Z3 worker pool.

#### `terrane oracle grammar`

Export canonical grammar masks for constrained decoding engines (`llama.cpp`, Outlines, Guidance, XGrammar, vLLM):

| Flag | Description |
| :--- | :--- |
| `--format <gbnf\|ebnf>` | Output grammar format: `gbnf` (default, `llama.cpp` GBNF) or `ebnf` (W3C/ISO EBNF) |
| `--target <trn\|spec>` | Language grammar target: `trn` (default, canonical `.trn` SSA/ANF IR) or `spec` (VerifiedMark `0.5` `.trn.v.md`) |
| `-o, --out <path>` | Write grammar to `<path>` instead of stdout |

#### `terrane oracle eval [batch.jsonl]`

Evaluate a batch of JSONL candidate completions from `[batch.jsonl]` (or stdin when omitted or `-`) across parallel Z3 worker processes, emitting one deterministic JSONL reward record per input line in original order.

| Flag | Description |
| :--- | :--- |
| `-j, --jobs <N>` | Parallel verification worker count (default: `1`) |
| `-o, --out <path>` | Write JSONL results to `<path>` instead of stdout |
| `--smt-mode <mode>` | Default SMT integer model (`unbounded`, `checked`, `bv`) |
| `--overflow` | Enable checked integer overflow verification by default |
| `--no-cache` | Bypass `.terrane/cache/proofs/` BLAKE3 proof cache |
| `--z3 <path\|wasm>` | Custom Z3 solver binary or Wasm module |

**Input JSONL fields:** `id` (string or integer), `spec` (inline `.trn.v.md`), `code` (inline `.trn`), `spec_path` / `code_path` (on-disk alternatives), optional `mode` (`verify` default, `check`, or `lint`), and optional `overflow` (`unbounded` | `checked` | `bv`).

**Output JSONL fields:** `id`, `passed`, `stage`, `reward` (`0.0000`–`1.0000`), `proved`, `total`, `scenarios`, `wasm_bytes`, `elapsed_ms`, and optional `error` / `witness` (`smt` | `scenario` | `vacuity`). Shaped rewards advance monotonically across compiler stages: `parse` (`0.00`) < `spec_parse` (`0.05`) < `check` (`0.10`) < `capability` (`0.15`) < `link` (`0.20`) < `overlay` (`0.25`) < `proof` (`0.30`–`0.75` proportional to `proved/total`) < `wasm` (`0.80`) < `scenario` (`0.85`) < `vacuity` (`0.95`) < `ok` (`1.00`).

### `terrane lex <file>` / `terrane parse <file>` / `terrane bootstrap`

Low-level compiler-development commands used when hacking on Terrane's self-hosted compiler passes:

- `terrane lex <file> [--json]` — Tokenize a `.trn` file with `sexpr_lexer.wasm`.
- `terrane parse <file> [--json]` — Parse a `.trn` file into its canonical AST with `sexpr_parser.wasm`.
- `terrane bootstrap [--check] [-o <dir>] [--compiler-dir <dir>]` — Recompile and verify bit-exact convergence of the 12 `.wasm` compiler seeds in `plates/compiler/.trn/bootstrap/`.

See [[Contributing & Self-Hosting|Contributing-and-Self-Hosting]] for full compiler-contributor workflows.

---

## Environment Variables

| Variable | Used By | Purpose |
| :--- | :--- | :--- |
| `TERRANE_HOME` | `install.sh` / `install.ps1` / `upgrade` | Toolchain install root (default: `~/.terrane` on Unix, `%LOCALAPPDATA%\terrane` on Windows) |
| `TERRANE_VERSION` | `install.sh` / `install.ps1` | Pin a specific release version during installation (e.g. `0.9.0`) |
| `TERRANE_WITH_Z3=1` | `install.sh` / `install.ps1` | Also download a pinned sibling `z3` binary into `toolchains/<ver>/bin/` |
| `TERRANE_BASE_URL` | `install.sh` / `install.ps1` | Custom mirror base URL for release artifacts |
| `TERRANE_RELEASE_URL` | `scripts/bootstrap-stage0.sh` | Custom Stage-0 release mirror when bootstrapping from source |
| `TERRANE_PROFILE_HZ` | `--profile` native binaries / `terrane profile` | `SIGPROF` sampling frequency in Hz (`50..=10000`, default `2000`) |
| `TERRANE_PROFILE_RAW` | `--profile` native binaries | Output path for raw TSV CPU/allocation profile data written cleanly on process exit (`SIGINT`/`SIGTERM` or return) |
| `TERRANE_PROFILE_FOLDED` | `--profile` native binaries | Output path for FlameGraph-compatible folded stack counts written on exit |
| `NO_COLOR` / `CLICOLOR_FORCE` / `TERM` | `std/io/term` | Standard terminal ANSI styling overrides |
| `OTEL_*` | `ext/otel/export` | OpenTelemetry endpoint, service name, and header configuration |
