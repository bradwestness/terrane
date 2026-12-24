# ffi/telemetry

Capability-gated cross-platform host hardware telemetry collector (`Only: alloc, ffi`) combining
Z3-verified pure parsers with native OS C FFI telemetry probes:
- **Linux (`libc.so.6`):** reads `/proc/stat` (aggregate CPU jiffies), `/proc/meminfo` (`MemTotal` /
  `MemAvailable`), `/sys/class/thermal/thermal_zone*/temp` (millidegrees C), and DRM GPU busy%
  (`/sys/class/drm/card0/device/gpu_busy_percent`)
- **Windows (`Kernel32.dll`):** `GetSystemTimes` (idle/kernel/user FILETIME) and
  `GlobalMemoryStatusEx` (`MEMORYSTATUSEX` 64-byte struct: memory load %, total & available RAM)
- **macOS (`libSystem.B.dylib`):** `sysctlbyname("hw.memsize")`, Mach `host_statistics` (`HOST_CPU_LOAD_INFO`
  with live delta CPU%), `host_statistics64` (`HOST_VM_INFO64` + `getpagesize()` active+wired RAM), and `getloadavg` fallback

## Constants
- `TELEMETRY_BACKEND_NONE = 0`
- `TELEMETRY_BACKEND_LINUX = 1`
- `TELEMETRY_BACKEND_MACOS = 2`
- `TELEMETRY_BACKEND_WIN32 = 3`

## Permissions
- Only: `alloc, ffi`

## Dependencies
- `ffi/cabi` (allow: `alloc, ffi`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Overflow: checked

## Invariants
- `TelemetryHost`: `len(syms) == 12 and len(prev_cpu) == 4`

## Behavior

### `telemetry_calc_pct(used: int, total: int) -> int`
Computes clamped integer percentage `0..=100` for `used / total` (`0` when `total <= 0`).
- Returns `0 <= result <= 100`

| used | total | returns |
| --- | --- | --- |
| 0 | 0 | 0 |
| 50 | 100 | 50 |
| 750 | 1000 | 75 |
| 120 | 100 | 100 |
| -5 | 100 | 0 |

### `telemetry_parse_millic(raw: bytes) -> int`
Parses a Linux sysfs thermal value (e.g. `"54321\n"` millidegrees C) into integer degrees Celsius
(`0..=150`, returning `0` on invalid input).
- Returns `0 <= result <= 150`

| raw | returns |
| --- | --- |
| "54321\n" | 54 |
| "72000" | 72 |
| "bad" | 0 |
| "" | 0 |

### `telemetry_parse_meminfo_kb(meminfo: bytes, key: bytes) -> int`
Extracts the integer kilobyte value for `key` (e.g. `"MemTotal:"` or `"MemAvailable:"`) from Linux
`/proc/meminfo` text, returning `0` if absent.
- Returns `result >= 0`

| meminfo | key | returns |
| --- | --- | --- |
| "MemTotal:       16384000 kB\nMemAvailable:    8192000 kB\n" | "MemTotal:" | 16384000 |
| "MemTotal:       16384000 kB\nMemAvailable:    8192000 kB\n" | "MemAvailable:" | 8192000 |
| "" | "MemTotal:" | 0 |

### `telemetry_parse_proc_stat_cpu_pct(stat_text: bytes) -> int`
Computes aggregate non-idle CPU utilization (`0..=100`) from the leading `cpu ...` jiffies line of
Linux `/proc/stat`.
- Returns `0 <= result <= 100`

| stat_text | returns |
| --- | --- |
| "cpu  200 0 100 700 0 0 0 0\n" | 30 |
| "cpu  0 0 0 1000\n" | 0 |
| "" | 0 |

### `telemetry_open_lib(lib_path: bytes) -> TelemetryHost`
Loads the host OS telemetry C library (`libc.so.6`, `libSystem.B.dylib`, or `Kernel32.dll` when
`lib_path` is empty).
- Given `len(lib_path) <= 4096`
- Unchecked: `dynamic C FFI OS telemetry boundary`

### `telemetry_open() -> TelemetryHost`
Auto-discovers and loads the host OS hardware telemetry backend.
- Unchecked: `dynamic C FFI OS telemetry boundary`

### `telemetry_is_ready(t: TelemetryHost) -> bool`
Returns `true` iff `t` loaded a valid OS telemetry backend.
- Unchecked: `inspects FFI handle fields on TelemetryHost`

### `telemetry_backend(t: TelemetryHost) -> int`
Returns `TELEMETRY_BACKEND_LINUX` (`1`), `TELEMETRY_BACKEND_MACOS` (`2`),
`TELEMETRY_BACKEND_WIN32` (`3`), or `TELEMETRY_BACKEND_NONE` (`0`).
- Unchecked: `inspects FFI backend tag on TelemetryHost`

### `telemetry_sample(t: TelemetryHost) -> HostSample`
Collects one live hardware telemetry sample (`cpu_pct`, `mem_pct`, `mem_total_mb`, `mem_used_mb`,
`gpu_pct`, `temp_c`, `ok`) from the host OS via C FFI.
- Unchecked: `dynamic C FFI live OS telemetry probe`

### `telemetry_close(t: TelemetryHost) -> unit`
Unloads the OS telemetry shared library handle.
- Unchecked: `dynamic C FFI OS telemetry close boundary`
