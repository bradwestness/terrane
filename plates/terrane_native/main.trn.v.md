# terrane_native/main

Standalone zero-Rust native `terrane` CLI entrypoint supporting `--help`, `--version`, `lex [--json]`,
`parse [--json]`, `check [--json]`, `graph <file> [--json]`, `prove [--json]` (via direct-kernel POSIX `smt.z3`), recursive `lint <dir|file> [--json]` (via
direct-kernel `fs.list`), `verify <spec|dir> [--json]` (single-spec and recursive directory verification with bare-metal Z3 counterexample witness extraction via `cli/workspace/paths::{smt_parse_bundle, smt_parse_get_value}`, bare-metal example/table/case/property/sequence/fuzz/stateful scenario execution via `28_scenarios.trn` & `29_fuzz.trn` (with `{"kind":"fuzz","seed":...}` falsification witnesses), `## Expect Failure` evaluation on `## Behavior` specs, native `## Imports` attestation verification (`--attestations`), fail-closed `dependencies` rejection for `## Implements` behavioral subtyping in the zero-Wasmtime binary, `verifiedmark-report/0.3` JSON output with `evidence[]` via `cli/workspace/vm_report`, multi-file `.trn/`, cross-plate dependency linking, monotonic ancestor `_plate.trn.v.md` policy/capability/budget composition, structural complexity guards `E0401`–`E0405`, `## Invariants` expansion, and spec-authoritative contract overlay via `cli/workspace/policy` + `cli/spec/hydrate` + `compiler/spec_verify`), `plate inspect <name>`, `plate verify <name>`,
`wit <spec>`, `openapi <spec> [-o <out>]`, `doc <specs_dir> --out <dir>`, `init [name] [--lib|--workspace] [--force]`,
`std list [filter] [--plates-dir <dir>] [--json]`, `bootstrap [--check] [--compiler-dir <dir>] [--out <dir>]`
(compiles all 12 compiler passes + `cli.wasm` directly on bare metal and verifies bit-exact seed equality),
`test [dir] [--filter <sub_str>]` (discovers `tests/*.trn.v.md` suites including `## Expect Failure` specs, `## Routes` validation via `cli/http/wire`, and `## Bindings` DI linking, executing pure/`alloc`/`io` zero-arg `-> bool` `## Tests` natively on bare metal via `(host fs.exec ...)`),
`serve <plate> [--host 127.0.0.1] [--port 8080] [--verify] [--release]` (synthesizes and executes a standalone bare-metal POSIX TCP HTTP/1.1 server via `cli/http/{wire,dispatch}`, `net.tcp_*`, and in-memory `db.*` with zero Rust or Wasmtime — completing **24/24 (100%)** CLI command parity),
`run <plate|file> [-- <args...>]` (compiles to a temporary native executable and runs it directly with forwarded arguments via `(host fs.exec_args ...)`),
`build <plate> [--native|--component] [-o <out>]`
(multi-module Plate resolution, cross-plate dependency linking, WebAssembly Component emission, and bit-exact self-rebuilding),
`plate compose <consumer.wasm> --dep <alias>=<provider.wasm> --out <out.wasm>` (shared-nothing WebAssembly Component composition via `cli/component/compose`),
`plate push <plate> <oci-ref> [--component]` and `plate pull <oci-ref> [--hash <blake3>] [--out <dir>]` (OCI Distribution Spec v1.1 push/pull with SHA-256 + BLAKE3 Merkle verification via `cli/oci` + direct-kernel `curl`),
`emit` (`.wasm`), `emit --component` (WebAssembly Component via `cli/component/emit`), `emit --native` (directly executable `0755` ARM64 Mach-O & Linux x86-64 ELF64
binaries), and `mcp` (full 9/9 JSON-RPC 2.0 stdio MCP compiler-oracle server via `cli/mcp/proto`, supporting
`terrane_graph_put`, `terrane_graph_snapshot`, `terrane_check`, `terrane_prove`, `terrane_prove_fn`, `terrane_verify_spec`, `terrane_verify_file`, `terrane_run`, and `terrane_std_catalog`).

The native version flag, MCP identity, and generated docs use the Terrane release version.

## Permissions
- Only: `alloc, io, fs, smt`

## Dependencies
- `std` (allow: `alloc, fs`)
- `cli/argv` (allow: `alloc`)
- `cli/component` (allow: `alloc`)
- `cli/doc` (allow: `alloc, fs`)
- `cli/init` (allow: `alloc, fs`)
- `cli/mcp` (allow: `alloc`)
- `cli/oci` (allow: `alloc, fs`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/spec` (allow: `alloc`)
- `cli/verify` (allow: `alloc, fs`)
- `cli/http` (allow: `alloc`)
- `cli/workspace` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `native` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `main() -> int`

Reads OS command-line arguments via `(host io.args)`, dispatches through `cli/argv/router::parse_argv`,
and executes `lex`, `parse`, `check`, `prove`, `lint`, `emit` (`.wasm`), and `emit --native` directly
on bare metal without Rust or Wasmtime.

- Returns `result >= 0`
