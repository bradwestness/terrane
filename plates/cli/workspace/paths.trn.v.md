# cli/workspace/paths

Self-hosted standalone Plate companion path resolution (`resolve_spec_module_path`),
default build output paths, CSV `i64` argument parsing (`parse_i64_csv`), and canonical CLI
report formatters (`check`, `prove`, `verify`, `doc`, `plate inspect`) built on
`std/core/cursor`, `std/core/parse`, and `std/alloc/str_buf`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 200,000
- Overflow: checked

## Behavior

### `resolve_spec_module_path(spec_path: bytes) -> bytes`

Maps `<dir>/<name>.trn.v.md` to `<dir>/.trn/<name>.trn` (and `<name>.trn.v.md` to `.trn/<name>.trn`), leaving non-`.trn.v.md` paths unchanged.

- Given `len(spec_path) <= 4096`
- Returns `len(result) <= len(spec_path) + 8`

| spec_path | returns |
| --- | --- |
| "plates" | "plates" |
| "plates/std" | "plates/std" |
| "plates/examples/arena_sum.trn.v.md" | "plates/examples/.trn/arena_sum.trn" |
| "/repo/plates/compiler/ir_checker.trn.v.md" | "/repo/plates/compiler/.trn/ir_checker.trn" |
| "foo.trn.v.md" | ".trn/foo.trn" |
| ".trn.v.md" | ".trn.v.md" |

### `default_build_output_path(plate_dir: bytes, plate_name: bytes, aot: bool) -> bytes`

Computes `<plate_dir>/.trn/build/<leaf>.wasm` (or `.cwasm` when `aot` is true).

- Given `len(plate_dir) <= 2048 and len(plate_name) <= 256`
- Returns `len(result) >= 15`

| plate_dir | plate_name | aot | returns |
| --- | --- | --- | --- |
| "plates/greeter" | "greeter" | false | "plates/greeter/.trn/build/greeter.wasm" |
| "plates/std/core" | "std/core" | true | "plates/std/core/.trn/build/core.cwasm" |
| "." | "app" | false | "./.trn/build/app.wasm" |

### `parse_i64_csv(raw: bytes) -> buf`

Parses comma-separated signed 64-bit integers into `[0, count, v0, v1, ...]` on success or `[1, bad_start, bad_len]` on the first invalid token.

- Given `len(raw) <= 4096`
- Returns `len(result) >= 2`

| raw | returns |
| --- | --- |
| "" | [0, 0] |
| "   " | [0, 0] |
| "7,-8, 10" | [0, 3, 7, -8, 10] |
| "42" | [0, 1, 42] |
| "1,abc,3" | [1, 2, 3] |

### `format_check_summary(fn_count: int, effects: bytes, contract_count: int, checker_bytes: int, fuel: int, arena: int) -> bytes`

Formats the human-readable `terrane check` summary line.

- Given `len(effects) <= 256`
- Returns `len(result) >= 20`

| fn_count | effects | contract_count | checker_bytes | fuel | arena | returns |
| --- | --- | --- | --- | --- | --- | --- |
| 3 | "alloc" | 5 | 31579 | 1200 | 4096 | "self-hosted check ok: 3 fn(s), effects=[alloc], contracts=5 (checker=31579B, fuel=1200, arena=4096B)" |

### `format_prove_summary(module: bytes, proved: int, total: int, vcgen_bytes: int, fuel: int, arena: int) -> bytes`

Formats the human-readable `terrane prove` summary line.

- Given `len(module) <= 256`
- Returns `len(result) >= 20`

| module | proved | total | vcgen_bytes | fuel | arena | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "ring_math" | 9 | 9 | 52230 | 5000 | 8192 | "self-hosted prove ring_math: 9/9 obligations proved (vcgen=52230B, fuel=5000, arena=8192B)" |

### `format_verify_summary(passed: bool, module: bytes, spec: bytes, proved: int, total: int, scenarios: int, wasm_bytes: int, peak_fuel: int, peak_arena: int) -> bytes`

Formats the human-readable `terrane verify` summary line.

- Given `len(module) <= 256 and len(spec) <= 256`
- Returns `len(result) >= 16`

| passed | module | spec | proved | total | scenarios | wasm_bytes | peak_fuel | peak_arena | returns |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| true | "greeter/main" | "greeter/main" | 4 | 4 | 3 | 231 | 80 | 64 | "verify ok: 'greeter/main' satisfies spec 'greeter/main' (proofs=4/4, scenarios=3, wasm=231B, peak_fuel=80, peak_arena=64B)" |

### `format_doc_summary(modules: int, plates: int, functions: int, out_dir: bytes) -> bytes`

Formats the human-readable `terrane doc` summary line.

- Given `len(out_dir) <= 2048`
- Returns `len(result) >= 16`

| modules | plates | functions | out_dir | returns |
| --- | --- | --- | --- | --- |
| 43 | 14 | 212 | "docs-out" | "doc ok: 43 modules, 14 plates, 212 functions -> docs-out" |

### `format_plate_summary(name: bytes, merkle: bytes, perms: bytes, entrypoint: bytes, includes_csv: bytes, members_nul: bytes, member_count: int) -> bytes`

Formats the full multi-line `terrane plate inspect` output.

- Given `len(name) <= 256 and len(merkle) <= 128 and len(perms) <= 256 and len(entrypoint) <= 256 and len(includes_csv) <= 1024 and len(members_nul) <= 65536`
- Returns `len(result) >= 16`

| name | merkle | perms | entrypoint | includes_csv | members_nul | member_count | returns |
| --- | --- | --- | --- | --- | --- | --- | --- |
| "greeter" | "abc123" | "io, alloc" | "greeter/main::main" | "" | "greeter/main  (fns=1, mod=blake3:deadbeef)" | 1 | "plate: greeter\nmerkle: blake3:abc123\npermissions: io, alloc\nentrypoint: greeter/main::main\nmembers (1):\n  - greeter/main  (fns=1, mod=blake3:deadbeef)\n" |

### `is_module_source(source: bytes) -> bool`

Returns `true` iff `source` begins (ignoring leading ASCII whitespace and `;` line comments) with `(module` followed by whitespace, `(`, `)`, `;`, or end-of-input.

- Given `len(source) <= 4194304`

| source | returns |
| --- | --- |
| "(module foo)" | true |
| "  ; comment\n(  module bar)" | true |
| "(fn f (params) (ret unit) (body))" | false |
| "(module_extra foo)" | false |
| "" | false |

### `derive_project_slug(raw_leaf: bytes) -> bytes`

Sanitizes a directory basename into a valid lowercase project slug (`a-z`, `0-9`, `-`, `_`, leading/trailing `-` trimmed; falling back to `"app"` if the result does not start with `a-z`).

- Given `len(raw_leaf) <= 1024`
- Returns `len(result) >= 1`

| raw_leaf | returns |
| --- | --- |
| "My Cool App!" | "my-cool-app" |
| "123-num" | "app" |
| "terrane_demo" | "terrane_demo" |
| "---" | "app" |

### `parse_entrypoint_args(req_tlv: bytes) -> bytes`

Parses CLI string arguments against an executable Plate entrypoint's parameter schema
`[u32 pcnt, (u32 pname, u8 ty_tag, u32 ty_name)*, u32 acnt, (u32 arg)*]` (`ty_tag`: `1=i64`,
`2=i32`, `3=bool`, `4=bytes`, `0=other`). Returns `[0, u32 out_cnt, (u8 val_tag, ...)*]`
(`val_tag`: `1=i64`, `2=i32`, `3=bool`, `4=bytes`) or `[1, utf8_error...]`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

| req_tlv | returns |
| --- | --- |
| b"\x00\x00\x00\x00\x00\x00\x00\x00" | b"\x00\x00\x00\x00\x00" |
| b"\x00\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00a" | b"\x01entrypoint takes 0 arguments, but 1 argument(s) were supplied" |

#### Case "empty request returns error"
- req_tlv: b""
- returns: b"\x01parse_entrypoint_args: truncated request"

### `format_test_suite_report(req_tlv: bytes) -> bytes`

Formats the multi-line CLI output for `terrane test` from a binary report TLV
`[u8 passed, u32 specs_run, u32 specs_passed, u32 tests_passed, u32 root_len, root, u8 has_filter, u32 filter_len, filter, (u8 passed, u8 exp_fail, u32 spec, u32 sc_passed, u32 ob_proved, u32 ob_total, i64 fuel, u32 arena, u32 fcnt, (u32 stage, u32 msg)*)*]`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

### `smt_parse_get_value(req_tlv: bytes) -> bytes`

Parses Z3 `(get-value ...)` stdout against `(display_name, smt_name)` witness symbol pairs
(`[u32 stdout_len][stdout][u32 sym_cnt]([u32 disp][u32 smt])*`), extracting balanced values and
normalizing `(- N)`, 16-hex `#x...`, and 64-bit `#b...` literals into signed decimal strings.
Returns `[u32 cnt]([u32 disp][u32 value])*`.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 4`

### `smt_parse_bundle(bundle: bytes) -> bytes`

Parses a `;@@QUERY` SMT-LIB2 obligation bundle (plus `;@@ERROR` and `;@@STATS pool_used=U pool_cap=C`)
into `[0][u64 pool_used][u64 pool_cap][u32 qcnt]([u32 fn][u32 kind][u32 line][u32 col][u32 scnt]([u32 u][u32 s])*[u32 script])*`
or `[1][u32 err_msg]` when `;@@ERROR ` is present.

- Given `len(bundle) <= 134217728`
- Returns `len(result) >= 1`
