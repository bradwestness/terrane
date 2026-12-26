# host_telemetry/core

100% Z3-verified pure/alloc telemetry core (`Only: alloc`, zero `ffi`) providing:
- Threshold alerting FSM with hysteresis band `[low_thresh, high_thresh)` and cooldown enforcement
- Deterministic SVG area & sparkline graph generator (`render_area_svg`)
- Native Pave desktop WebView HTML dashboard renderer (`render_dashboard_html`)
- Compact Win32/macOS/Linux tray tooltip formatter (`format_tray_tooltip`)
- CSV telemetry snapshot exporter (`export_csv_snapshot`)

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 1,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Overflow: checked

## Behavior

### `alert_state_init() -> AlertState`
Returns a fresh inactive `AlertState` with `fire_count == 0` and `last_fired_sec == 0`.
- Returns `not result.active and result.fire_count == 0 and result.last_fired_sec == 0`

### `alert_eval(st: AlertState, val: int, high_thresh: int, low_thresh: int, cooldown_sec: int, now_sec: int) -> AlertDecision`
Evaluates telemetry value `val` against hysteresis thresholds (`low_thresh < high_thresh`) and
`cooldown_sec` at timestamp `now_sec`. Proved never to fire inside the hysteresis band
(`val < high_thresh`) or while cooling down (`st.fire_count > 0 and now_sec - st.last_fired_sec < cooldown_sec`).
- Given `0 <= low_thresh and low_thresh < high_thresh and high_thresh <= 200 and cooldown_sec >= 0 and cooldown_sec <= 86400 and now_sec >= 0 and now_sec <= 4000000000 and st.last_fired_sec >= 0 and st.last_fired_sec <= now_sec and st.fire_count >= 0 and st.fire_count <= 1000000`
- When `val < high_thresh`, returns `not result.should_notify`
- When `st.active`, returns `not result.should_notify`
- When `st.fire_count > 0 and now_sec - st.last_fired_sec < cooldown_sec`, returns `not result.should_notify`

### `format_tray_tooltip(cpu: int, mem: int, gpu: int, temp_c: int) -> bytes`
Formats a compact tray/menu-bar status label (e.g. `"CPU 32% | RAM 58% | GPU 14% | 52C"`), guaranteed
to fit within Win32's 127-byte `NOTIFYICONDATAA.szTip` ceiling.
- Given `0 <= cpu <= 100 and 0 <= mem <= 100 and 0 <= gpu <= 100 and 0 <= temp_c <= 150`
- Returns `len(result) >= 16`

| cpu | mem | gpu | temp_c | returns |
| --- | --- | --- | --- | --- |
| 32 | 58 | 14 | 52 | "CPU 32% | RAM 58% | GPU 14% | 52C" |
| 0 | 0 | 0 | 0 | "CPU 0% | RAM 0% | GPU 0% | 0C" |

### `render_area_svg(samples: buf, count: int, max_val: int, stroke_hex: bytes, label: bytes, unit_str: bytes) -> bytes`
Renders a deterministic dark-mode SVG area sparkline (`280x84`) for `samples[0..count]` scaled to
`max_val`.
- Given `count >= 0 and count <= 60 and count <= len(samples) and max_val >= 1 and max_val <= 1000`
- Returns `len(result) >= 40`

### `export_csv_snapshot(cpu_hist: buf, mem_hist: buf, gpu_hist: buf, temp_hist: buf, count: int) -> bytes`
Exports `count` telemetry history rows as RFC 4180 CSV (`seq,cpu_pct,mem_pct,gpu_pct,temp_c\n`).
- Given `count >= 0 and count <= 60 and count <= len(cpu_hist) and count <= len(mem_hist) and count <= len(gpu_hist) and count <= len(temp_hist)`
- Returns `len(result) >= 32`

### `render_dashboard_html(cpu_svg: bytes, mem_svg: bytes, gpu_svg: bytes, temp_svg: bytes, status_line: bytes, alert_banner: bytes, webhook_configured: bool) -> bytes`
Renders the complete self-contained light/dark adaptive Pave desktop WebView popup HTML page
embedding all four SVG area sparklines, alert status, Keychain webhook status, and incremental
`window.__htUpdate(...)` DOM patching hook.
- Returns `len(result) >= 120`

### `render_dashboard_patch_js(cpu_svg: bytes, mem_svg: bytes, gpu_svg: bytes, temp_svg: bytes, status_line: bytes, alert_banner: bytes, is_dark: bool) -> bytes`
Renders a safely JS-escaped `window.__htUpdate(...)` call for flicker-free 1 Hz incremental DOM
and light/dark theme updates inside the live WebView.
- Given `len(cpu_svg) <= 4096 and len(mem_svg) <= 4096 and len(gpu_svg) <= 4096 and len(temp_svg) <= 4096 and len(status_line) <= 256 and len(alert_banner) <= 256`
- Returns `len(result) >= 24`
