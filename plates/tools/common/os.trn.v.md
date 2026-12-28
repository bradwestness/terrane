# tools/common/os

Thin native OS capability helpers (`host_is_windows`, `host_tmp_path`, `default_plates_root`, `mkdir_p`, sibling sub-binary dispatch via `(host fs.self_exe)` + `(host fs.exec_args)`, and silent sibling delegation to `terrane-build` and `terrane-verify`).

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `host_is_windows() -> bool`

Detects whether the current host OS is Windows by checking for `C:\Windows\System32\kernel32.dll`.

### `host_cpu_count() -> int`

Detects available container-aware CPU cores (`/proc/self/status` `Cpus_allowed_list:` capped by
`/sys/fs/cgroup/cpu.max`, falling back to `/sys/devices/system/cpu/online` on Linux and `4` on
other platforms) clamped to `1..=16` as the default parallel worker count for `terrane verify`,
`terrane test`, `terrane build --all`, and `terrane bootstrap`.

- Returns `1 <= result <= 16`

### `host_target_triple() -> bytes`

Detects the current host target triple (`"x86_64-pc-windows-msvc"`, `"aarch64-apple-darwin"`, `"aarch64-unknown-linux-gnu"`, or `"x86_64-unknown-linux-gnu"`).

### `host_tmp_path(name: bytes, is_exe: bool) -> bytes`

Returns a platform-appropriate temporary path for `name` (`.terrane_tmp_<name>[.exe]` on Windows, `/tmp/<name>` on Unix).

### `default_plates_root() -> bytes`

Returns `"."` if `./_plate.trn.v.md` exists without a `plates/` subdirectory, otherwise `"plates"`.

### `bundled_plates_root() -> bytes`

Locates the active `plates/` directory (containing `std/`, `ext/`, and `ffi/`), checking in order:
1. Explicit `--plates-dir` / `--specs-dir` CLI option (if passed before `--`),
2. `TERRANE_PLATES_DIR` environment variable (when `<dir>/std/_plate.trn.v.md` exists),
3. Installed toolchain locations relative to `(host fs.self_exe)` (`<exe_dir>/plates`,
   `<parent(exe_dir)>/plates`, `<parent(exe_dir)>/share/terrane/plates`, and versioned
   `<root>/toolchains/<current>/{bin/,}plates`),

returning a forward-slash-normalized path (`len <= 1024`) or `""` when not present.

- Returns `len(result) <= 1024`

### `argv_plates_dir_opt() -> bytes`

Extracts the normalized `--plates-dir` / `--specs-dir` CLI option value from `(host io.args)`
(stopping at `--`), or returns `""` when not supplied.

- Returns `len(result) <= 1024`
- Unchecked: `reads --plates-dir or --specs-dir from process argv up to --`

### `link_roots_for_spec(spec_path: bytes) -> bytes`

Returns the combined fallback search root string (`<bundled_plates_root>\0<spec_dir>`) for
`cli/plate/linker::link_module_with_root` so standalone Plates anywhere on disk resolve their own
sibling modules (`views/*`, `assets`) alongside bundled `std/` and `ext/`.

- Returns `len(result) <= 1024`
- Unchecked: `combines bundled_plates_root with normalized parent directory of spec_path`

### `mkdir_p(path: bytes) -> unit`

Recursively creates directory components for `path` (supporting `'/'` and `'\\'`) via `(host fs.mkdir ...)`.

### `active_version() -> bytes`

Returns the active version from `<root>/current` when running inside a versioned `~/.terrane` layout, or falls back to `tools/common/util::release_version()`.

- Returns `len(result) <= 64`

### `resolve_sibling_or_current(self_exe: bytes, tool_name: bytes, is_windows: bool) -> bytes`

Resolves `tool_name` either as `<self_dir>/<tool_name>[.exe]` directly beside `self_exe` or, for versioned `<root>/bin/terrane[.exe]` shims, via `<root>/current` -> `<root>/toolchains/<ver>/bin/<tool_name>[.exe]`.

### `exec_sibling_tool(tool_name: bytes, argv_nul: bytes) -> int`

Locates `tool_name` via `resolve_sibling_or_current` and executes it with NUL-delimited `argv_nul` via `(host fs.exec_args)`, returning the child exit code (or `127` if the tool is missing).

### `emit_native_via_builder(src: bytes, tmp_tag: bytes, out_bin: bytes) -> int`

Compiles Terrane IR `src` to a native executable at `out_bin` by invoking sibling `terrane-build __emit_native`, returning `0` on success or `-1` on failure.

### `build_component_via_builder(plate_arg: bytes, out_wasm: bytes) -> int`

Builds a WebAssembly Component for `plate_arg` into `out_wasm` via sibling `terrane-build __emit_component`.

### `verify_via_sibling(target: bytes) -> int`

Verifies `target` via sibling `terrane-verify verify <target>`.

### `verify_file_json_via_sibling(spec_path: bytes, out_path: bytes) -> int`

Verifies a single spec file via sibling `terrane-verify __verify_file_json <spec_path> <out_path>`.

### `verify_quiet_via_sibling(target: bytes, use_cache: bool) -> int`

Verifies a spec file or Plate directory quietly via sibling `terrane-verify __verify_quiet <target> <1|0>` (silent on success; prints diagnostics to stderr on failure).

### `prove_quiet_via_sibling(trn_path: bytes, use_cache: bool) -> int`

Proves a bare `.trn` module quietly via sibling `terrane-verify __prove_quiet <trn_path> <1|0>` (silent on success; prints diagnostics to stderr on failure).
