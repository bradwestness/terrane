# cli/argv/router

Self-hosted `terrane` CLI argument parser, flag validator, help/version formatter, and
binary TLV command planner built on `std/core/cursor`, `std/alloc/str_buf`, and
`std/alloc/str_map`.

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_argv(argv_nul: bytes, version: bytes) -> bytes`

Parses NUL-delimited CLI arguments (`arg1\0arg2\0...`, without `argv[0]`) into a tagged binary response (`out[0] == 0` for a valid TLV command plan `[cmd_id, tag, len_u32_le, payload...]`, `out[0] == 1` for `--help`/`--version` text, or `out[0] == 2` for usage/flag validation errors).

- Given `len(argv_nul) <= 65536 and len(version) <= 64`
- Returns `len(result) >= 1`

| argv_nul | version | returns |
| --- | --- | --- |
| "--version" | "0.1.0" | b"\x01terrane 0.1.0\n" |
| "-V" | "0.1.0" | b"\x01terrane 0.1.0\n" |
| "mcp" | "0.1.0" | b"\x00\x0f" |
| b"check\x00foo.trn\x00--json" | "0.1.0" | b"\x00\x01\x01\x07\x00\x00\x00foo.trn\x02\x00\x00\x00\x00" |
| b"prove\x00a.trn\x00--overflow\x00--smt-mode\x00bv" | "0.1.0" | b"\x02error: '--overflow' cannot be combined with '--smt-mode'\n" |
| b"prove\x00a.trn\x00--smt-mode\x00bogus" | "0.1.0" | b"\x02error: invalid --smt-mode 'bogus' (expected unbounded, checked, or bv)\n" |
| "bogus" | "0.1.0" | b"\x02error: unknown command 'bogus' (run 'terrane --help')\n" |
| "check" | "0.1.0" | b"\x02error: missing required argument <file> for 'check'\n" |
| b"doc\x00plates" | "0.1.0" | b"\x02error: missing required option --out <path> for 'doc'\n" |

### `argv_status_code(argv_nul: bytes, version: bytes) -> int`

Returns the status byte (`0` = parsed command, `1` = help/version print, `2` = usage error) of `parse_argv`.

- Given `len(argv_nul) <= 65536 and len(version) <= 64`
- Returns `0 <= result <= 2`

| argv_nul | version | returns |
| --- | --- | --- |
| "" | "0.1.0" | 2 |
| "--help" | "0.1.0" | 1 |
| b"prove\x00--help" | "0.1.0" | 1 |
| b"run\x00greeter\x00--\x00Alice" | "0.1.0" | 0 |
| b"run\x00app\x00--fs-root\x00./data\x00--fs-read-only" | "0.1.0" | 0 |
| b"plate\x00inspect\x00std\x00--json" | "0.1.0" | 0 |
| b"plate\x00verify\x00std\x00--specs-dir=plates" | "0.1.0" | 0 |
| b"emit\x00a.trn\x00-o\x00a.wasm" | "0.1.0" | 0 |
| b"emit\x00a.trn" | "0.1.0" | 2 |
| b"bootstrap\x00--check" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--bogus" | "0.1.0" | 2 |
| b"init\x00demo\x00--lib" | "0.1.0" | 0 |
| b"init\x00demo\x00--workspace\x00--force" | "0.1.0" | 0 |
| b"init\x00demo\x00--web" | "0.1.0" | 0 |
| b"init\x00demo\x00--api\x00--force" | "0.1.0" | 0 |
| b"init\x00demo\x00--lib\x00--workspace" | "0.1.0" | 2 |
| b"init\x00demo\x00--web\x00--api" | "0.1.0" | 2 |
| b"std\x00list\x00alloc\x00--json" | "0.1.0" | 0 |
| b"std\x00bogus" | "0.1.0" | 2 |
| b"test" | "0.1.0" | 0 |
| b"test\x00plates\x00--filter\x00json\x00--json" | "0.1.0" | 0 |
| b"test\x00plates\x00-j\x004" | "0.1.0" | 0 |
| b"verify\x00plates/std\x00--jobs\x008" | "0.1.0" | 0 |
| b"verify\x00.\x00--plates-dir\x00/tmp/plates" | "0.1.0" | 0 |
| b"build\x00.\x00--plates-dir\x00/tmp/plates" | "0.1.0" | 0 |
| b"prove\x00a.trn\x00-j\x004" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--jobs\x004" | "0.1.0" | 2 |
| b"test\x00--bogus" | "0.1.0" | 2 |
| b"serve\x00orders_api\x00--port\x008080\x00--verify" | "0.1.0" | 0 |
| b"serve\x00--host\x00127.0.0.1\x00--port\x000" | "0.1.0" | 0 |
| b"serve\x00--bogus" | "0.1.0" | 2 |
| b"lint\x00plates\x00--profile\x00wasm\x00--json" | "0.1.0" | 0 |
| b"lint\x00conformance/valid\x00--profile\x00core" | "0.1.0" | 0 |
| b"lint\x00a.md\x00--profile\x00bogus" | "0.1.0" | 2 |
| b"lint\x00--bogus" | "0.1.0" | 2 |
| b"build\x00greeter\x00--aot\x00--release" | "0.1.0" | 0 |
| b"emit\x00a.trn\x00-o\x00a.cwasm\x00--aot\x00--release" | "0.1.0" | 0 |
| b"run\x00greeter\x00--release\x00--\x00Alice" | "0.1.0" | 0 |
| b"serve\x00orders_api\x00--release\x00--port\x008080" | "0.1.0" | 0 |
| b"verify\x00plates\x00--release" | "0.1.0" | 2 |
| b"test\x00plates\x00--release" | "0.1.0" | 2 |
| b"openapi\x00orders_api" | "0.1.0" | 0 |
| b"openapi\x00orders_api\x00-o\x00openapi.json" | "0.1.0" | 0 |
| b"openapi\x00--bogus" | "0.1.0" | 2 |
| b"doc\x00plates\x00-o\x00api-docs\x00--logo\x00assets/icon.png" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--logo\x00icon.png" | "0.1.0" | 2 |
| b"emit\x00a.trn\x00-o\x00a.wasm\x00--component" | "0.1.0" | 0 |
| b"build\x00greeter\x00--component" | "0.1.0" | 0 |
| b"build\x00greeter\x00--native" | "0.1.0" | 0 |
| b"build\x00greeter\x00--native\x00--target\x00linux-arm64" | "0.1.0" | 0 |
| b"build\x00greeter\x00--target\x00macos-arm64" | "0.1.0" | 0 |
| b"build\x00greeter\x00--target\x00windows-x86_64" | "0.1.0" | 0 |
| b"build\x00greeter\x00--target\x00x86_64-unknown-linux-gnu" | "0.1.0" | 0 |
| b"build\x00greeter\x00--target\x00llvm" | "0.1.0" | 0 |
| b"build\x00greeter\x00--target\x00llvm-ir" | "0.1.0" | 0 |
| b"build\x00greeter\x00--target\x00bogus" | "0.1.0" | 2 |
| b"emit\x00a.trn\x00-o\x00a\x00--native" | "0.1.0" | 0 |
| b"emit\x00a.trn\x00-o\x00a\x00--target\x00linux-arm64" | "0.1.0" | 0 |
| b"emit\x00a.trn\x00-o\x00a.ll\x00--target\x00llvm" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--component" | "0.1.0" | 2 |
| b"check\x00a.trn\x00--native" | "0.1.0" | 2 |
| b"check\x00a.trn\x00--target\x00linux-arm64" | "0.1.0" | 2 |
| b"plate\x00compose\x00app.wasm\x00--dep\x00clock=fake.wasm\x00-o\x00out.wasm" | "0.1.0" | 0 |
| b"plate\x00compose\x00app.wasm" | "0.1.0" | 2 |
| b"plate\x00pull\x00ghcr.io/org/math:0.1.0\x00--hash\x00blake3:abcd" | "0.1.0" | 0 |
| b"plate\x00pull" | "0.1.0" | 2 |
| b"plate\x00push\x00greeter\x00ghcr.io/org/greeter:0.1.0\x00--component" | "0.1.0" | 0 |
| b"plate\x00push\x00greeter" | "0.1.0" | 2 |
| b"upgrade\x00--check\x00--json" | "0.1.0" | 0 |
| b"upgrade\x00--version\x000.6.0" | "0.1.0" | 0 |
| b"upgrade\x00--rollback" | "0.1.0" | 0 |
| b"upgrade\x00--source\x00http://127.0.0.1:8080" | "0.1.0" | 0 |
| b"upgrade\x00--bogus" | "0.1.0" | 2 |
| b"build\x00greeter\x00--native\x00--no-cache" | "0.1.0" | 0 |
| b"build\x00greeter\x00--native\x00--no-verify" | "0.1.0" | 0 |
| b"run\x00greeter\x00--no-verify" | "0.1.0" | 0 |
| b"emit\x00a.trn\x00-o\x00a\x00--native\x00--no-verify" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--no-verify" | "0.1.0" | 2 |
| b"emit\x00a.trn\x00-o\x00a.wasm\x00--no-cache" | "0.1.0" | 0 |
| b"verify\x00plates\x00--no-cache" | "0.1.0" | 0 |
| b"test\x00plates\x00--no-cache" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--no-cache" | "0.1.0" | 2 |
| b"dev\x00examples/weather" | "0.1.0" | 0 |
| b"dev\x00examples/weather\x00--interval\x00200\x00--verify\x00--\x00serve\x00--port\x008080" | "0.1.0" | 0 |
| b"dev\x00examples/weather\x00--max-reloads\x002\x00--no-cache" | "0.1.0" | 0 |
| b"dev\x00--bogus" | "0.1.0" | 2 |
| b"fetch" | "0.1.0" | 0 |
| b"fetch\x00examples/app\x00--frozen\x00--json" | "0.1.0" | 0 |
| b"fetch\x00.\x00--check\x00--lockfile\x00custom.lock" | "0.1.0" | 0 |
| b"fetch\x00--bogus" | "0.1.0" | 2 |
| "lsp" | "0.1.0" | 0 |
| b"lsp\x00--bogus" | "0.1.0" | 2 |
| b"oracle\x00grammar" | "0.1.0" | 0 |
| b"oracle\x00grammar\x00--format\x00ebnf\x00--target\x00spec\x00-o\x00spec.ebnf" | "0.1.0" | 0 |
| b"oracle\x00grammar\x00--format\x00bogus" | "0.1.0" | 2 |
| b"oracle\x00grammar\x00--target\x00bogus" | "0.1.0" | 2 |
| b"oracle\x00eval" | "0.1.0" | 0 |
| b"oracle\x00eval\x00batch.jsonl\x00-j\x004\x00--no-cache\x00-o\x00out.jsonl" | "0.1.0" | 0 |
| b"oracle\x00bogus" | "0.1.0" | 2 |
| b"build\x00--all\x00-j\x004" | "0.1.0" | 0 |
| b"build\x00--all\x00plates/tools\x00-o\x00out\x00--native\x00--no-verify\x00--jobs\x005\x00--json" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--all" | "0.1.0" | 2 |
| b"gen\x00db\x00schema.md\x00--dialect\x00postgres\x00-o\x00plates/shop_db" | "0.1.0" | 0 |
| b"gen\x00client\x00--openapi\x00api.json\x00--name\x00pet_api\x00-o\x00plates/pet_api" | "0.1.0" | 0 |
| b"gen\x00--check\x00plates/shop_db" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--openapi\x00api.json" | "0.1.0" | 2 |
| b"build\x00greeter\x00--native\x00--profile" | "0.1.0" | 0 |
| b"emit\x00a.trn\x00-o\x00a\x00--native\x00--profile" | "0.1.0" | 0 |
| b"profile\x00greeter\x00--hz\x002000\x00--top\x0015\x00--svg\x00out.svg\x00--folded\x00out.folded\x00--json\x00--\x00arg1" | "0.1.0" | 0 |
| b"profile\x00greeter\x00--no-verify" | "0.1.0" | 0 |
| "profile" | "0.1.0" | 2 |
| b"check\x00a.trn\x00--svg\x00out.svg" | "0.1.0" | 2 |
| "clean" | "0.1.0" | 0 |
| b"clean\x00--all\x00--json" | "0.1.0" | 0 |
| b"clean\x00--bogus" | "0.1.0" | 2 |
| b"prove\x00a.trn\x00--emit-proof\x00cert.json" | "0.1.0" | 0 |
| b"verify\x00a.trn.v.md\x00--emit-proof\x00cert.json" | "0.1.0" | 0 |
| b"verify\x00--check-proof\x00cert.json" | "0.1.0" | 0 |
| b"verify\x00a.trn.v.md\x00--check-proof\x00cert.json" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--emit-proof\x00cert.json" | "0.1.0" | 2 |
| b"prove\x00a.trn\x00--check-proof\x00cert.json" | "0.1.0" | 2 |
| b"prove\x00a.trn\x00--validate-opt" | "0.1.0" | 0 |
| b"verify\x00a.trn.v.md\x00--validate-opt" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--validate-opt" | "0.1.0" | 2 |
| b"init\x00demo\x00--desktop" | "0.1.0" | 0 |
| b"init\x00demo\x00--desktop\x00--web" | "0.1.0" | 2 |
| b"init\x00demo\x00--mobile" | "0.1.0" | 0 |
| b"init\x00demo\x00--mobile\x00--desktop" | "0.1.0" | 2 |
| b"init\x00demo\x00--slipform" | "0.1.0" | 0 |
| b"init\x00demo\x00--slipform\x00--web" | "0.1.0" | 2 |
| b"bundle\x00examples/host_telemetry" | "0.1.0" | 0 |
| b"bundle\x00examples/host_telemetry\x00-o\x00out\x00--target\x00macos-arm64\x00--no-verify\x00--json" | "0.1.0" | 0 |
| b"bundle\x00examples/mobile_notes\x00-o\x00out\x00--target\x00android-arm64\x00--no-verify\x00--json" | "0.1.0" | 0 |
| b"bundle\x00examples/mobile_notes\x00-o\x00out\x00--target\x00aarch64-linux-android" | "0.1.0" | 0 |
| b"build\x00examples/mobile_notes\x00--native\x00--target\x00android-x86_64" | "0.1.0" | 0 |
| b"bundle\x00examples/mobile_notes\x00-o\x00out\x00--target\x00ios-arm64\x00--no-verify\x00--json" | "0.1.0" | 0 |
| b"bundle\x00examples/mobile_notes\x00-o\x00out\x00--target\x00aarch64-apple-ios" | "0.1.0" | 0 |
| b"install\x00examples/host_telemetry\x00--no-verify\x00--json" | "0.1.0" | 0 |
| b"install\x00examples/host_telemetry\x00-o\x00/tmp/prefix" | "0.1.0" | 0 |
| b"install\x00--bogus" | "0.1.0" | 2 |
| "coverage" | "0.1.0" | 0 |
| b"coverage\x00plates/std\x00--static\x00--format\x00lcov\x00-o\x00cov.info\x00--min-spec\x0080\x00--min-branch\x0050" | "0.1.0" | 0 |
| b"coverage\x00plates/std\x00--format\x00bogus" | "0.1.0" | 2 |
| b"symbolize\x00./app\x000x401234\x00--json" | "0.1.0" | 0 |
| b"symbolize\x00./app\x00--trace\x00crash.log\x00--base\x000x400000" | "0.1.0" | 0 |
| b"bundle\x00examples/notes\x00--target\x00oci\x00--tag\x00v1.0.0\x00--port\x008080\x00-o\x00app.tar" | "0.1.0" | 0 |
| b"bundle\x00examples/notes\x00--target\x00oci-multi\x00-o\x00multi.tar" | "0.1.0" | 0 |
| b"plate\x00push\x00examples/notes\x00ghcr.io/org/notes:v1\x00--image\x00--target\x00oci-multi\x00--port\x008080" | "0.1.0" | 0 |
| b"gen\x00docker\x00examples/notes\x00--services\x00postgres,redis\x00--port\x008080\x00-o\x00out" | "0.1.0" | 0 |
| b"dev\x00examples/notes\x00--compose\x00--compose-file\x00compose.yaml\x00--compose-down" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--compose" | "0.1.0" | 2 |
| b"symbolize\x00./app\x00--list" | "0.1.0" | 0 |
| "symbolize" | "0.1.0" | 2 |
| b"check\x00a.trn\x00--trace\x00crash.log" | "0.1.0" | 2 |
| "outdated" | "0.1.0" | 0 |
| b"outdated\x00.\x00--index\x00idx.json\x00--advisories\x00adv.json\x00--offline\x00--json" | "0.1.0" | 0 |
| "update" | "0.1.0" | 0 |
| b"update\x00ext/postgres\x00--index\x00idx.json\x00--allow-cap-change\x00--dry-run\x00--json" | "0.1.0" | 0 |
| "audit" | "0.1.0" | 0 |
| b"audit\x00.\x00--db\x00adv.json\x00--offline\x00--json" | "0.1.0" | 0 |
| b"check\x00a.trn\x00--allow-cap-change" | "0.1.0" | 2 |

### `tool_for_cmd(cmd_id: int) -> int`

Maps a validated CLI command ID (`1..=40`) to its owning capability-scoped tool binary (`1` = `terrane-verify`, `2` = `terrane-build`, `3` = `terrane-net`, `4` = `terrane-mcp`, or `0` if out of range).

- Returns `0 <= result <= 4`

| cmd_id | returns |
| --- | --- |
| 0 | 0 |
| 1 | 1 |
| 2 | 1 |
| 3 | 1 |
| 4 | 2 |
| 5 | 2 |
| 6 | 2 |
| 7 | 1 |
| 8 | 2 |
| 9 | 4 |
| 10 | 4 |
| 11 | 1 |
| 12 | 1 |
| 13 | 4 |
| 14 | 1 |
| 15 | 4 |
| 16 | 4 |
| 17 | 4 |
| 18 | 1 |
| 19 | 3 |
| 20 | 1 |
| 21 | 4 |
| 22 | 2 |
| 23 | 3 |
| 24 | 3 |
| 25 | 3 |
| 26 | 3 |
| 27 | 3 |
| 28 | 4 |
| 29 | 1 |
| 30 | 1 |
| 31 | 4 |
| 32 | 2 |
| 33 | 2 |
| 34 | 2 |
| 35 | 2 |
| 36 | 1 |
| 37 | 2 |
| 38 | 3 |
| 39 | 3 |
| 40 | 3 |
| 41 | 0 |
