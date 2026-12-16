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
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 200,000
- Overflow: checked

## Functions

### `resolve_spec_module_path(spec_path: bytes) -> bytes`

Maps `<dir>/<name>.trn.md` to `<dir>/.trn/<name>.trn` (and `<name>.trn.md` to `.trn/<name>.trn`), leaving non-`.trn.md` paths unchanged.

#### Contracts
- Given `len(spec_path) <= 4096`
- Returns `len(result) <= len(spec_path) + 8`

#### Examples
| spec_path | returns |
| --- | --- |
| "plates" | "plates" |
| "plates/std" | "plates/std" |
| "plates/examples/arena_sum.trn.md" | "plates/examples/.trn/arena_sum.trn" |
| "/repo/plates/compiler/ir_checker.trn.md" | "/repo/plates/compiler/.trn/ir_checker.trn" |
| "foo.trn.md" | ".trn/foo.trn" |
| ".trn.md" | ".trn.md" |

### `default_build_output_path(plate_dir: bytes, plate_name: bytes, aot: bool) -> bytes`

Computes `<plate_dir>/.trn/build/<leaf>.wasm` (or `.cwasm` when `aot` is true).

#### Contracts
- Given `len(plate_dir) <= 2048 && len(plate_name) <= 256`
- Returns `len(result) >= 15`

#### Examples
| plate_dir | plate_name | aot | returns |
| --- | --- | --- | --- |
| "plates/greeter" | "greeter" | false | "plates/greeter/.trn/build/greeter.wasm" |
| "plates/std/core" | "std/core" | true | "plates/std/core/.trn/build/core.cwasm" |
| "." | "app" | false | "./.trn/build/app.wasm" |

### `parse_i64_csv(raw: bytes) -> buf`

Parses comma-separated signed 64-bit integers into `[0, count, v0, v1, ...]` on success or `[1, bad_start, bad_len]` on the first invalid token.

#### Contracts
- Given `len(raw) <= 4096`
- Returns `len(result) >= 2`

#### Examples
| raw | returns |
| --- | --- |
| "" | [0, 0] |
| "   " | [0, 0] |
| "7,-8, 10" | [0, 3, 7, -8, 10] |
| "42" | [0, 1, 42] |
| "1,abc,3" | [1, 2, 3] |

### `format_check_summary(fn_count: int, effects: bytes, contract_count: int, checker_bytes: int, fuel: int, arena: int) -> bytes`

Formats the human-readable `terrane check` summary line.

#### Contracts
- Given `len(effects) <= 256`
- Returns `len(result) >= 20`

#### Examples
| fn_count | effects | contract_count | checker_bytes | fuel | arena | returns |
| --- | --- | --- | --- | --- | --- | --- |
| 3 | "alloc" | 5 | 31579 | 1200 | 4096 | "self-hosted check ok: 3 fn(s), effects=[alloc], contracts=5 (checker=31579B, fuel=1200, arena=4096B)" |

### `format_prove_summary(module: bytes, proved: int, total: int, vcgen_bytes: int, fuel: int, arena: int) -> bytes`

Formats the human-readable `terrane prove` summary line.

#### Contracts
- Given `len(module) <= 256`
- Returns `len(result) >= 20`

#### Examples
| module | proved | total | vcgen_bytes | fuel | arena | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "ring_math" | 9 | 9 | 52230 | 5000 | 8192 | "self-hosted prove ring_math: 9/9 obligations proved (vcgen=52230B, fuel=5000, arena=8192B)" |

### `format_verify_summary(passed: bool, module: bytes, spec: bytes, proved: int, total: int, scenarios: int, wasm_bytes: int, peak_fuel: int, peak_arena: int) -> bytes`

Formats the human-readable `terrane verify` summary line.

#### Contracts
- Given `len(module) <= 256 && len(spec) <= 256`
- Returns `len(result) >= 16`

#### Examples
| passed | module | spec | proved | total | scenarios | wasm_bytes | peak_fuel | peak_arena | returns |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| true | "greeter/main" | "greeter/main" | 4 | 4 | 3 | 231 | 80 | 64 | "verify ok: 'greeter/main' satisfies spec 'greeter/main' (proofs=4/4, scenarios=3, wasm=231B, peak_fuel=80, peak_arena=64B)" |

### `format_doc_summary(modules: int, plates: int, functions: int, out_dir: bytes) -> bytes`

Formats the human-readable `terrane doc` summary line.

#### Contracts
- Given `len(out_dir) <= 2048`
- Returns `len(result) >= 16`

#### Examples
| modules | plates | functions | out_dir | returns |
| --- | --- | --- | --- | --- |
| 43 | 14 | 212 | "docs-out" | "doc ok: 43 modules, 14 plates, 212 functions -> docs-out" |

### `format_plate_summary(name: bytes, merkle: bytes, perms: bytes, entrypoint: bytes, includes_csv: bytes, members_nul: bytes, member_count: int) -> bytes`

Formats the full multi-line `terrane plate inspect` output.

#### Contracts
- Given `len(name) <= 256 && len(merkle) <= 128 && len(perms) <= 256 && len(entrypoint) <= 256 && len(includes_csv) <= 1024 && len(members_nul) <= 65536`
- Returns `len(result) >= 16`

#### Examples
| name | merkle | perms | entrypoint | includes_csv | members_nul | member_count | returns |
| --- | --- | --- | --- | --- | --- | --- | --- |
| "greeter" | "abc123" | "io, alloc" | "greeter/main::main" | "" | "greeter/main  (fns=1, mod=blake3:deadbeef)" | 1 | "plate: greeter\nmerkle: blake3:abc123\npermissions: io, alloc\nentrypoint: greeter/main::main\nmembers (1):\n  - greeter/main  (fns=1, mod=blake3:deadbeef)\n" |
