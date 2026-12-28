# ext/testcontainers/spec

Pure, Z3-verified container specification builders, safe NUL-delimited `argv` encoders
(with zero shell interpolation and strict `std/proc/cmd` argument bounds), `docker`/`podman`
output parsers (`tc_parse_port_output`, `tc_trim_container_id`), and byte-substring matching
for Testcontainers readiness checks.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Constants
- `WAIT_TCP = 0`
- `WAIT_LOG = 1`
- `WAIT_EXEC = 2`
- `DEFAULT_TIMEOUT_MS = 60000`
- `MAX_ARGV_BYTES = 1900`
- `MAX_ARGV_ITEMS = 60`

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `tc_spec_new(image: bytes, exposed_port: int) -> ContainerSpec`
Creates a `ContainerSpec` for `image` exposing container TCP port `exposed_port` with default
TCP readiness wait (`WAIT_TCP`) and `DEFAULT_TIMEOUT_MS` (`60000` ms).
- Returns `result.exposed_port == exposed_port and result.wait_kind == 0 and result.timeout_ms == 60000`

### `tc_spec_with_env(spec: ContainerSpec, key: bytes, val: bytes) -> ContainerSpec`
Appends `key=val` to `spec.env_lines` (newline-delimited) when `key` is non-empty and contains no
NUL or newline bytes.
- Returns `result.exposed_port == spec.exposed_port and len(result.env_lines) >= len(spec.env_lines)`

### `tc_spec_with_arg(spec: ContainerSpec, arg: bytes) -> ContainerSpec`
Appends command argument `arg` to `spec.cmd_lines` (newline-delimited) when `arg` is non-empty
and contains no NUL or newline bytes.
- Returns `result.exposed_port == spec.exposed_port and len(result.cmd_lines) >= len(spec.cmd_lines)`

### `tc_spec_with_wait_tcp(spec: ContainerSpec, timeout_ms: int) -> ContainerSpec`
Configures TCP-connect readiness waiting with timeout `timeout_ms` (clamped to `>= 1000` ms).
- Returns `result.exposed_port == spec.exposed_port and result.wait_kind == 0 and result.timeout_ms >= 1000`

### `tc_spec_with_wait_log(spec: ContainerSpec, needle: bytes, timeout_ms: int) -> ContainerSpec`
Configures container log-substring readiness waiting for `needle` with timeout `timeout_ms`
(clamped to `>= 1000` ms).
- Returns `result.exposed_port == spec.exposed_port and result.wait_kind == 1 and result.timeout_ms >= 1000`

### `tc_spec_with_wait_exec(spec: ContainerSpec, exec_lines: bytes, timeout_ms: int) -> ContainerSpec`
Configures in-container `exec` exit-code-0 readiness waiting with newline-separated argv
`exec_lines` and timeout `timeout_ms` (clamped to `>= 1000` ms).
- Returns `result.exposed_port == spec.exposed_port and result.wait_kind == 2 and result.timeout_ms >= 1000`

### `tc_spec_with_label(spec: ContainerSpec, label_val: bytes) -> ContainerSpec`
Sets the `terrane.tc.suite` label value on `spec`.
- Returns `result.exposed_port == spec.exposed_port and len(result.label_val) == len(label_val)`

### `tc_spec_with_network(spec: ContainerSpec, network_name: bytes, container_name: bytes) -> ContainerSpec`
Attaches `spec` to bridge network `network_name` (`--network`) and optional DNS alias/name
`container_name` (`--name`) when non-empty and free of control/newline characters.
- Returns `result.exposed_port == spec.exposed_port`

### `tc_spec_with_mount(spec: ContainerSpec, mount_spec: bytes) -> ContainerSpec`
Appends a bind mount specification (`-v <mount_spec>`) to `spec.mount_lines` when non-empty and
free of control/newline characters.
- Returns `result.exposed_port == spec.exposed_port and len(result.mount_lines) >= len(spec.mount_lines)`

### `tc_build_run_argv(spec: ContainerSpec) -> bytes`
Builds the NUL-delimited `argv` for `<cli> run -d --rm --label terrane.testcontainer=1 [--label terrane.tc.suite=<label>] [--network <net>] [--name <name>] -p 127.0.0.1::<port> [-v <mount> ...] [-e K=V ...] <image> [cmd_args...]`.
Returns `""` fail-closed when `spec.image` is empty, `spec.exposed_port` is outside `1..=65535`,
or the encoded `argv` would exceed `MAX_ARGV_BYTES` (`1900`) or `MAX_ARGV_ITEMS` (`60`).
- Returns `len(result) <= 1900`
- When `1 <= spec.exposed_port <= 65535 and len(spec.image) == 1 and load_u8(spec.image, 0) >= 32 and len(spec.env_lines) == 0 and len(spec.cmd_lines) == 0 and len(spec.label_val) == 0 and len(spec.network_name) == 0 and len(spec.container_name) == 0 and len(spec.mount_lines) == 0`, returns `len(result) > 0`

### `tc_build_exec_argv(container_id: bytes, exec_lines: bytes) -> bytes`
Builds the NUL-delimited `argv` for `<cli> exec <container_id> <arg0> <arg1> ...` from
newline-delimited `exec_lines`. Returns `""` fail-closed if `container_id` or `exec_lines` is
empty or exceeds `MAX_ARGV_BYTES` / `MAX_ARGV_ITEMS`.
- Returns `len(result) <= 1900`

| container_id | exec_lines | returns |
| --- | --- | --- |
| "" | "redis-cli\nping" | "" |
| "abc123" | "" | "" |
| "abc123" | "redis-cli\nping" | b"exec\x00abc123\x00redis-cli\x00ping" |

### `tc_parse_port_output(stdout_bytes: bytes) -> int`
Parses `<cli> port <id> <port>/tcp` output (e.g. `"127.0.0.1:41235\n"`, `"0.0.0.0:32768\n[::]:32768\n"`,
`"[::1]:54321\n"`) and returns the first mapped host port in `1..=65535`, or `-1` on invalid input.
- Returns `result == -1 or (1 <= result <= 65535)`

| stdout_bytes | returns |
| --- | --- |
| "" | -1 |
| "127.0.0.1:41235\n" | 41235 |
| "0.0.0.0:32768\n[::]:32768\n" | 32768 |
| "[::1]:54321\r\n" | 54321 |
| "127.0.0.1:99999\n" | -1 |
| "no-colon-here" | -1 |

### `tc_trim_container_id(stdout_bytes: bytes) -> bytes`
Extracts and trims the last non-empty line from `<cli> run -d` stdout (ignoring any trailing
CR/LF/spaces or earlier preamble lines), returning `""` if none or if invalid whitespace/control
characters remain.
- Returns `len(result) <= len(stdout_bytes)`

| stdout_bytes | returns |
| --- | --- |
| "" | "" |
| "  9f8e7d6c5b4a \r\n" | "9f8e7d6c5b4a" |
| "Trying to pull...\n0123456789abcdef\n\n" | "0123456789abcdef" |
| "   \n\t\r\n" | "" |

### `tc_contains_bytes(haystack: bytes, needle: bytes) -> bool`
Returns `true` iff `needle` appears as a contiguous byte slice inside `haystack` (always `true`
for empty `needle`).

| haystack | needle | returns |
| --- | --- | --- |
| "SQL Server is now ready for client connections\n" | "now ready for client" | true |
| "starting up..." | "ready" | false |
| "abc" | "" | true |
| "" | "a" | false |
