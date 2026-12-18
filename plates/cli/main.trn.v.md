# cli/main

Executable entrypoint and unified self-hosted ABI for the `terrane` CLI and MCP oracle server,
composing `cli/argv/router`, `cli/mcp/proto`, and `std/io/console`.

## Dependencies
- `std` (allow: `alloc, io`)
- `cli/argv` (allow: `alloc`)
- `cli/mcp` (allow: `alloc`)
- `cli/workspace` (allow: `alloc, fs`)
- `cli/doc` (allow: `alloc, fs`)
- `cli/plate` (allow: `alloc, fs`)
- `cli/bootstrap` (allow: `alloc, fs, wasm`)
- `cli/verify` (allow: `alloc, fs, smt, wasm`)
- `cli/init` (allow: `alloc, fs`)
- `cli/oci` (allow: `alloc, fs, http`)
- `cli/component` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)
- `cli/http` (allow: `alloc`)
- `native` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `main(args: string) -> int`

Executable Plate entrypoint for `terrane run cli -- <args...>`: converts space-delimited arguments to NUL-delimited `argv`, routes via `cli/argv/router::parse_argv`, prints help/version/error output via `std/io/console::print`, and returns `0` on success or `2` on usage error.

- Given `len(args) <= 4096`
- Returns `0 <= result <= 2`

| args | returns |
| --- | --- |
| "--version" | 0 |
| "--help" | 0 |
| "mcp" | 0 |
| "bogus-cmd" | 2 |

### `parse_argv(argv_nul: bytes, version: bytes) -> bytes`

Parses NUL-delimited CLI arguments into a canonical TLV command plan (`0`), printable help/version text (`1`), or usage error (`2`).

- Given `len(argv_nul) <= 65536 and len(version) <= 64`
- Returns `len(result) >= 1`

### `mcp_route_line(line: bytes, version: bytes) -> bytes`

Parses a JSON-RPC 2.0 request line into ignore (`0`), direct JSON-RPC response (`1`), or tool-dispatch TLV (`2`).

- Given `len(line) <= 1048576 and len(version) <= 64`
- Returns `len(result) >= 1`

### `mcp_wrap_tool_result(id_raw: bytes, payload_text: bytes, is_error: bool) -> bytes`

Serializes a JSON-RPC 2.0 MCP `tools/call` response envelope.

- Given `len(id_raw) <= 256 and len(payload_text) <= 1048576`
- Returns `len(result) >= 16`

### `resolve_spec_module_path(spec_path: bytes) -> bytes`

Maps `<dir>/<name>.trn.v.md` to `<dir>/.trn/<name>.trn`.

- Given `len(spec_path) <= 4096`
- Returns `len(result) <= len(spec_path) + 8`

### `parse_i64_csv(raw: bytes) -> buf`

Parses comma-separated signed 64-bit integers into `[0, count, v0, ...]` or `[1, bad_start, bad_len]`.

- Given `len(raw) <= 4096`
- Returns `len(result) >= 2`

### `format_check_summary(fn_count: int, effects: bytes, contract_count: int, checker_bytes: int, fuel: int, arena: int) -> bytes`

Formats the `terrane check` summary line.

- Given `len(effects) <= 256`
- Returns `len(result) >= 20`

### `format_prove_summary(module: bytes, proved: int, total: int, vcgen_bytes: int, fuel: int, arena: int) -> bytes`

Formats the `terrane prove` summary line.

- Given `len(module) <= 256`
- Returns `len(result) >= 20`

### `format_verify_summary(passed: bool, module: bytes, spec: bytes, proved: int, total: int, scenarios: int, wasm_bytes: int, peak_fuel: int, peak_arena: int) -> bytes`

Formats the `terrane verify` summary line.

- Given `len(module) <= 256 and len(spec) <= 256`
- Returns `len(result) >= 16`

### `format_doc_summary(modules: int, plates: int, functions: int, out_dir: bytes) -> bytes`

Formats the `terrane doc` summary line.

- Given `len(out_dir) <= 2048`
- Returns `len(result) >= 16`

### `format_plate_summary(name: bytes, merkle: bytes, perms: bytes, entrypoint: bytes, includes_csv: bytes, members_nul: bytes, member_count: int) -> bytes`

Formats the multi-line `terrane plate inspect` output.

- Given `len(name) <= 256 and len(merkle) <= 128 and len(perms) <= 256 and len(entrypoint) <= 256 and len(includes_csv) <= 1024 and len(members_nul) <= 65536`
- Returns `len(result) >= 16`

### `generate_docs(in_prefix: bytes, out_prefix: bytes, version: bytes, logo_name: bytes) -> bytes`

Generates complete Rustdoc-style static HTML & CSS API documentation from `.trn.v.md` specs under `in_prefix` into `out_prefix` via `cli/doc/generator` (embedding optional `version` in page footers and optional `logo_name` as brand icon & favicon).

- Given `len(in_prefix) <= 256 and len(out_prefix) <= 256 and len(version) <= 64 and len(logo_name) <= 64`
- Returns `len(result) >= 1`

### `resolve_plate(plate_name: bytes) -> bytes`

Resolves a Plate directory (or matching root `_plate.trn.v.md`), recursively loads `## Includes` with cycle detection, composes ancestor policy ceilings, resolves executable `## Entrypoint`s, and computes the canonical `terrane-plate-v1` BLAKE3 Merkle hash.

- Given `len(plate_name) <= 256`
- Returns `len(result) >= 1`

### `link_module(req_tlv: bytes) -> bytes`

Links a consumer module against its declared direct and transitive `## Dependencies` plates via `cli/plate/linker`, enforcing BLAKE3 Merkle hash pins, visibility, capability attenuation, contract/invariant overlay, and call-graph tree-shaking.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `plan_workspace(specs_label: bytes, src_label: bytes) -> bytes`

Discovers `.trn.v.md` specs and `.trn` modules across confined `specs/` and `src/` mounts via `cli/workspace/planner`, validates and composes ancestor `_plate.trn.v.md` policy chains, and resolves spec-to-module bindings into a deterministic TLV plan.

- Given `len(specs_label) <= 2048 and len(src_label) <= 2048`
- Returns `len(result) >= 1`

### `graph_node_hash(canonical_fn: bytes) -> bytes`

Computes the 16-hex-char BLAKE3-256 content hash of a canonical Terrane function IR string via `cli/workspace/graph`.

- Returns `len(result) == 16`

### `graph_analyze(req_tlv: bytes) -> bytes`

Computes the BLAKE3 module root hash, sorted reverse caller lists, and transitive reverse-caller invalidation set via `cli/workspace/graph`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `compute_runtime_sandbox_mask(cap_flags: int) -> int`

Derives the Wasmtime runtime capability sandbox mask (`0..=2047`) from packed `cap_flags`, or `-1` when unconstrained, via `cli/plate/resolver`.

- Returns `result == -1 or (0 <= result <= 2047)`

### `discover_executable_plates() -> bytes`

Discovers all executable Plates under the mounted plates root in sorted lexicographic order via `cli/plate/resolver`.

- Returns `len(result) >= 5`

### `run_bootstrap(check_only: bool, bootstrap_cli: bool, has_r0: bool, out_label: bytes) -> bytes`

Runs the complete 3-stage, 2-tier fixed-point compiler bootstrapper (`terrane bootstrap [--check]`) over mounted `compiler/`, `seed/`, `out/`, and optional `r0/` directories via `cli/bootstrap/driver`.

- Given `len(out_label) <= 2048`
- Returns `len(result) >= 1`

### `run_verify_pipeline(req_tlv: bytes) -> bytes`

Runs the complete 8-pass self-hosted verification pipeline (`spec_parser`, `plate_linker`, `sexpr_lexer`, `sexpr_parser`, `ir_checker`, `orchestrator`, `smt_vcgen` + `(host smt.solve)`, and `wasm_emit`) via `cli/verify/driver`.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `run_compile_verify(req_tlv: bytes) -> bytes`

Runs the unified self-hosted check, contract overlay, Z3 proof, and export-filtered Wasm emission pipeline via `cli/verify/driver`.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `init_project(name: bytes, mode: int, force: bool) -> bytes`

Scaffolds an idiomatic Terrane project (`0` = app, `1` = lib, `2` = workspace) into the mounted target root via `cli/init/scaffold`.

- Given `len(name) <= 256`
- Returns `len(result) >= 1`

### `list_std_catalog(filter: bytes, json: bool) -> bytes`

Lists verified `std/` modules, exported function signatures, and effective permissions from the mounted `std/` directory via `cli/init/catalog`.

- Given `len(filter) <= 256`
- Returns `len(result) >= 1`

### `sha256_digest(data: bytes) -> bytes`

Computes the 32-byte FIPS 180-4 SHA-256 digest of `data` via `std/alloc/sha256`.

- Returns `len(result) == 32`

### `sha256_hex(data: bytes) -> bytes`

Computes the 64-byte lowercase hexadecimal SHA-256 digest of `data` via `std/alloc/sha256`.

- Returns `len(result) == 64`

### `oci_validate_rel_path(rel: bytes) -> bool`

Validates a POSIX relative path inside an OCI Plate archive via `cli/oci/tar`.

- Given `len(rel) <= 4096`

### `oci_encode_ustar(files_tlv: bytes) -> bytes`

Encodes sorted `(path, data)` TLV entries as a deterministic POSIX USTAR archive via `cli/oci/tar`.

- Given `len(files_tlv) <= 33554432`
- Returns `len(result) >= 1`

### `oci_pack_plate_tar() -> bytes`

Packs canonical Plate files from the mounted filesystem root into a POSIX USTAR archive via `cli/oci/tar`.

- Returns `len(result) >= 1`

### `oci_unpack_plate_tar(tar_bytes: bytes) -> bytes`

Validates and extracts a POSIX USTAR archive into the mounted filesystem root via `cli/oci/tar`.

- Given `len(tar_bytes) <= 40000000`
- Returns `len(result) >= 1`

### `oci_parse_ref(raw: bytes) -> bytes`

Parses and validates an OCI Plate reference string via `cli/oci/ref_codec`.

- Given `len(raw) <= 4096`
- Returns `len(result) >= 1`

### `oci_encode_push_payloads(req_tlv: bytes) -> bytes`

Serializes OCI Plate config + Distribution Spec v1.1 manifest JSON and computes their `sha256:` digests via `cli/oci/manifest`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

### `oci_parse_manifest(raw_json: bytes, fallback_repo: bytes, expected_ref_digest: bytes) -> bytes`

Validates and parses an OCI Distribution Spec v1.1 manifest JSON document, checking optional digest pinning, locating plate/component layers, and validating plate metadata via `cli/oci/manifest`.

- Given `len(raw_json) <= 16777216 and len(fallback_repo) <= 4096 and len(expected_ref_digest) <= 256`
- Returns `len(result) >= 1`

### `oci_parse_token_response(raw_json: bytes) -> bytes`

Extracts `"token"` or `"access_token"` from an OCI Bearer token endpoint JSON response via `cli/oci/manifest`.

- Given `len(raw_json) <= 1048576`
- Returns `len(result) >= 1`

### `oci_push_remote(req_tlv: bytes) -> bytes`

Executes the OCI Distribution Spec v1.1 push protocol (config/tar/component blob upload + manifest PUT + Bearer token exchange) over capability-confined `http.request` via `cli/oci/registry`.

- Given `len(req_tlv) <= 67108864`
- Returns `len(result) >= 1`

### `oci_pull_remote(req_tlv: bytes) -> bytes`

Executes the OCI Distribution Spec v1.1 pull protocol (manifest GET + Bearer token exchange + SHA-256 verified blob downloads) over capability-confined `http.request` via `cli/oci/registry`.

- Given `len(req_tlv) <= 65536`
- Returns `len(result) >= 1`

### `oci_build_token_url(realm: bytes, service: bytes, scope: bytes) -> bytes`

Constructs a percent-encoded OCI Bearer token exchange URL from `realm`, optional `service`, and optional `scope` via `cli/oci/manifest`.

- Given `len(realm) <= 4096 and len(service) <= 1024 and len(scope) <= 1024`
- Returns `len(result) >= len(realm)`

### `component_compose(req_tlv: bytes) -> bytes`

Composes a consumer WebAssembly Component with zero or more named provider Components in isolated linear memories via `cli/component/compose`.

- Given `len(req_tlv) <= 33554432`
- Returns `len(result) >= 1`

### `component_emit(req_tlv: bytes) -> bytes`

Wraps a Terrane Core WebAssembly binary and serialized IR metadata into a WebAssembly Component Model binary via `cli/component/emit`.

- Given `len(req_tlv) <= 67108864`
- Returns `len(result) >= 1`

### `parse_spec_full(md_in: bytes) -> bytes`

Parses and hydrates a `.trn.v.md` specification document into a single self-contained `Spec` binary TLV (`[0x00][spec_tlv...]`) or structured error (`[0x01][u32_le line][utf8_msg...]`) via `cli/spec/hydrate`.

- Given `len(md_in) <= 16777216`
- Returns `len(result) >= 1`

### `parse_module_meta(src: bytes) -> bytes`

Decodes a Terrane `(module ...)` S-expression into flat binary metadata TLV via `cli/spec/ir_meta`.

- Given `len(src) <= 4194303`
- Returns `len(result) >= 1`

### `parse_function_meta(src: bytes) -> bytes`

Decodes a standalone Terrane `(fn ...)` S-expression into flat binary metadata TLV via `cli/spec/ir_meta`.

- Given `len(src) <= 4194303`
- Returns `len(result) >= 1`

### `format_verifiedmark_report_json(req_tlv: bytes) -> bytes`

Formats a verification report TLV into canonical `verifiedmark-report/0.2` JSON via `cli/workspace/vm_report`.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 2`

### `http_percent_decode(raw: bytes) -> bytes`

Percent-decodes `%XX` sequences via `cli/http/wire`.

- Given `len(raw) <= 65536`

### `http_percent_encode(raw: bytes) -> bytes`

RFC 3986 percent-encodes `raw` via `cli/http/wire`.

- Given `len(raw) <= 65536`

### `http_match_route(pattern: bytes, path: bytes) -> bytes`

Matches `path` against route `pattern` via `cli/http/wire`.

- Given `len(pattern) <= 4096 and len(path) <= 4096`
- Returns `len(result) >= 1`

### `http_decode_envelope(env: bytes) -> bytes`

Decodes a `std/http/server` response envelope via `cli/http/wire`.

- Given `len(env) <= 16777216`
- Returns `len(result) >= 1`

### `http_parse_request_head(head: bytes) -> bytes`

Parses an HTTP/1.1 request line and headers via `cli/http/wire`.

- Given `len(head) <= 65536`
- Returns `len(result) >= 1`

### `http_format_response_head(status: int, body_len: int, fuel: int, content_type: bytes, allow: bytes, headers_tlv: bytes) -> bytes`

Formats an HTTP/1.1 response status line and headers via `cli/http/wire`.

- Given `0 <= status <= 999 and 0 <= body_len <= 1073741824 and 0 <= fuel <= 9000000000000000000 and len(content_type) <= 1024 and len(allow) <= 1024 and len(headers_tlv) <= 65536`
- Returns `len(result) >= 16`

### `http_validate_routes(req_tlv: bytes) -> bytes`

Statically validates `## Routes` entries via `cli/http/wire`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 4`

### `http_dispatch_route(req_tlv: bytes) -> bytes`

Resolves an HTTP request against compiled `## Routes` and binds handler arguments into canonical `TypedVal` TLV via `cli/http/dispatch`.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `http_parse_bearer_challenge(header: bytes) -> bytes`

Parses `WWW-Authenticate: Bearer ...` via `cli/http/client`.

- Given `len(header) <= 8192`
- Returns `len(result) >= 1`

### `http_resolve_redirect(base: bytes, loc: bytes) -> bytes`

Resolves an HTTP redirect URL and origin parity via `cli/http/client`.

- Given `len(base) <= 4096 and len(loc) <= 4096`
- Returns `len(result) >= 5`

### `http_parse_response(raw: bytes, is_head: bool) -> bytes`

Parses an HTTP/1.1 client response (including chunked bodies) via `cli/http/client`.

- Given `len(raw) <= 67108864`
- Returns `len(result) >= 1`

### `http_parse_curl_headers(hdr_text: bytes) -> bytes`

Parses the final `HTTP/...` header block from `curl --dump-header` output via `cli/http/client`.

- Given `len(hdr_text) <= 262144`
- Returns `len(result) >= 1`

### `resolve_interface_bindings(req_tlv: bytes) -> bytes`

Resolves and verifies all reachable compile-time DI `## Interface` + `## Bindings` dependencies
(capability ceilings, export signatures, transitive linking, and Z3 behavioral subtyping proofs)
via `cli/verify/bindings`, returning VFS overlays or structured failures.

- Given `len(req_tlv) <= 8388608`
- Returns `len(result) >= 1`

### `merge_module_parts(req_tlv: bytes) -> bytes`

Merges 1..=64 private `.trn/<module>/*.trn` fragment files into one canonical `(module <ns> ...)`
source via `cli/plate/parts`, expanding per-part `(use ...)` aliases and checking namespace parity.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_budget_stress(wasm: bytes, req_tlv: bytes) -> bytes`

Runs automatic extremal boundary budget stress probes via `cli/verify/scenarios` and `wasm.exec` v2.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `run_mermaid_topology(req_tlv: bytes) -> bytes`

Verifies a closed-world Mermaid `flowchart` (`## Topology`) via `cli/verify/scenarios`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_mermaid_fsm(wasm: bytes, req_tlv: bytes) -> bytes`

Runs a Mermaid `stateDiagram-v2` transition grid via `cli/verify/scenarios` and `wasm.exec` v2.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_algebraic_property(wasm: bytes, req_tlv: bytes) -> bytes`

Runs a fuzz-backed algebraic/round-trip property via `cli/verify/scenarios` and `wasm.exec` v2.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_simulate_scenario(wasm: bytes, req_tlv: bytes) -> bytes`

Runs a multi-seed deterministic chaos simulation via `cli/verify/scenarios` and `wasm.exec` v2.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_typed_steps(wasm: bytes, req_tlv: bytes) -> bytes`

Runs `AssertEq`, `TypedCall`, or `Sequence` scenario steps via `cli/verify/scenarios` and `wasm.exec` v2.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `run_range_property(wasm: bytes, req_tlv: bytes) -> bytes`

Runs a range-sampled oracle property via `cli/verify/scenarios` and `wasm.exec` v2.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_stateful_scenario(wasm: bytes, req_tlv: bytes) -> bytes`

Runs a stateful virtual-host scenario via `cli/verify/scenarios` and `wasm.exec` v2.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `eval_expect_failure(req_tlv: bytes) -> bytes`

Evaluates a `## Expect Failure` contract via `cli/verify/scenarios`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `run_budget_stress_exports(wasm: bytes, req_tlv: bytes) -> bytes`

Runs extremal boundary budget stress probes directly from `exports_tlv` via `cli/verify/scenarios`.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `run_all_spec_scenarios(wasm: bytes, req_tlv: bytes) -> bytes`

Executes a complete hydrated `.trn.v.md` scenario batch (including `@file(...)` fixture resolution
and `## Tests` auto-execution) via `cli/verify/scenarios`.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

### `lint_specs(req_tlv: bytes) -> bytes`

Discovers and lints VerifiedMark `.trn.v.md` / `.v.md` specifications across mounted target roots via `cli/workspace/lint`, formatting either human-readable text or JSON diagnostics.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

### `export_openapi_md(spec_md: bytes) -> bytes`

Parses raw `.trn.v.md` bytes and emits OpenAPI 3.1.0 JSON via `cli/doc/openapi`.

- Given `len(spec_md) <= 16777216`
- Returns `len(result) >= 1`

### `export_wit_md(spec_md: bytes) -> bytes`

Parses raw `.trn.v.md` bytes and emits `.wit` world text via `cli/doc/openapi`.

- Given `len(spec_md) <= 16777216`
- Returns `len(result) >= 1`

### `export_openapi(mode: int, target: bytes, display_label: bytes) -> bytes`

Exports OpenAPI 3.1.0 + JSON Schema 2020-12 JSON for a standalone spec (`mode == 0`) or Plate (`mode == 1`) with ancestor `_plate.trn.v.md` ceiling composition via `cli/doc/openapi` and `cli/plate/resolver`.

- Given `len(target) <= 4096 and len(display_label) <= 4096`
- Returns `len(result) >= 1`

### `format_source_snippet(source: bytes, line: int, col: int) -> bytes`

Formats a 1-based `(line, col)` single-line source excerpt with a UTF-8 aligned caret (`  | <line>\n  | <spaces>^`) via `cli/workspace/diag_fmt`, returning `""` when blank or out of range.

- Given `len(source) <= 16777216 and 0 <= line <= 10000000 and 0 <= col <= 10000000`

### `format_check_report(source: bytes, words: buf) -> bytes`

Decodes and formats an `ir_checker.wasm` output buffer (`[status, fn_count, diag_count, hole_count, eff_mask, contract_count, (code, meta, detail)*]`) into a binary TLV diagnostic report via `cli/workspace/diag_fmt`.

- Given `len(source) <= 16777216 and len(words) <= 1024`
- Returns `len(result) >= 1`

### `compose_policy_chain(req_tlv: bytes) -> bytes`

Composes a chain of policy headers and formats all monotonic ceiling violations via `cli/workspace/policy`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

### `compose_ancestor_plates(req_tlv: bytes) -> bytes`

Parses raw ancestor `_plate.trn.v.md` files, composes monotonic ceilings & complexity limits, and merges `## Bindings` via `cli/workspace/policy`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

### `check_module_capabilities(req_tlv: bytes) -> bytes`

Validates capability allow/deny conflicts and per-function effect masks via `cli/workspace/policy`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

### `discover_test_specs() -> bytes`

Discovers sorted `**/tests/*.trn.v.md` test specs under the mounted filesystem root via `cli/workspace/policy`.

- Returns `len(result) >= 5`

### `parse_plate_manifest(raw_md: bytes) -> bytes`

Parses and validates a `_plate.trn.v.md` manifest document via `cli/workspace/manifest`.

- Given `len(raw_md) <= 1048576`
- Returns `len(result) >= 1`

### `is_module_source(source: bytes) -> bool`

Checks whether a Terrane IR snippet begins with a top-level `(module ...)` form via `cli/workspace/paths`.

- Given `len(source) <= 4194304`

### `derive_project_slug(raw_leaf: bytes) -> bytes`

Sanitizes a directory basename into a valid project slug via `cli/workspace/paths`.

- Given `len(raw_leaf) <= 1024`
- Returns `len(result) >= 1`

### `format_test_suite_report(req_tlv: bytes) -> bytes`

Formats `terrane test` CLI output via `cli/workspace/paths`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

### `format_check_diagnostics(req_tlv: bytes) -> bytes`

Formats `ir_checker` diagnostics via `cli/workspace/fmt`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

### `format_prove_report(req_tlv: bytes) -> bytes`

Formats `terrane prove` summary, telemetry, and obligation lines via `cli/workspace/fmt`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

### `format_verify_dir_report(req_tlv: bytes) -> bytes`

Formats `terrane verify <dir>` / `terrane plate verify` stdout & stderr via `cli/workspace/fmt`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 8`

### `format_graph_snapshot(req_tlv: bytes) -> bytes`

Formats `terrane graph` output via `cli/workspace/fmt`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

### `emit_native_macho_arm64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module directly into a standalone self-signed Apple Silicon ARM64 Mach-O executable via `native/emit`.

- Given `len(source) <= 3145728`
- Returns `len(result) >= 1`

### `emit_native_elf64_x86_64(source: bytes) -> bytes`

Compiles a Terrane `.trn` module directly into a standalone static Linux x86-64 ELF64 executable via `native/emit`.

- Given `len(source) <= 3145728`
- Returns `len(result) >= 1`

### `parse_entrypoint_args(req_tlv: bytes) -> bytes`

Parses CLI string arguments against an executable Plate entrypoint parameter schema via `cli/workspace/paths`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

### `to_wit_kebab(raw: bytes) -> bytes`

Converts a Terrane identifier into a valid WIT kebab-case identifier via `cli/component/abi`.

- Given `len(raw) <= 1024`
- Returns `len(result) >= 1`

### `http_sanitize_authority(raw: bytes, mode: int) -> bytes`

Validates and normalizes an HTTP/HTTPS URL (`mode == 0`) or `host:port` socket address (`mode == 1`) via `cli/http/wire`.

- Given `len(raw) <= 8192 and 0 <= mode <= 1`
- Returns `len(result) >= 1`

### `http_build_live_req(req_tlv: bytes) -> bytes`

Builds raw HTTP/1.1 TCP request headers or escaped `curl --config` payloads via `cli/http/wire`.

- Given `len(req_tlv) <= 65536`
- Returns `len(result) >= 1`

### `smt_parse_get_value(req_tlv: bytes) -> bytes`

Parses Z3 `(get-value ...)` witness output via `cli/workspace/paths`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 4`

### `smt_parse_bundle(bundle: bytes) -> bytes`

Parses a `;@@QUERY` / `;@@STATS` / `;@@ERROR` SMT-LIB2 bundle via `cli/workspace/paths`.

- Given `len(bundle) <= 134217728`
- Returns `len(result) >= 1`

### `encode_scenario_module_meta(src: bytes) -> bytes`

Encodes a Terrane `(module ...)` source into the `[fns][enums]` TLV consumed by `run_all_spec_scenarios` via `cli/spec/ir_meta`.

- Given `len(src) <= 4194303`
- Returns `len(result) >= 8`

### `component_emit_src(core_wasm: bytes, mod_src: bytes) -> bytes`

Parses `mod_src` via `cli/spec/ir_meta` and emits a WebAssembly Component Model binary via `cli/component/emit`.

- Given `len(core_wasm) <= 33554432 and len(mod_src) <= 4194303`
- Returns `len(result) >= 1`

### `decode_lex_tokens(src: bytes, words: buf) -> bytes`

Unpacks `sexpr_lexer` token words via `cli/spec/ir_meta`.

- Given `len(src) <= 4194303 and len(words) <= 2097152`
- Returns `len(result) >= 1`

### `decode_parse_summary(ast: buf) -> bytes`

Unpacks `sexpr_parser` AST header summary via `cli/spec/ir_meta`.

- Given `len(ast) <= 2097152`
- Returns `len(result) >= 1`
