# Host Telemetry Tray & WebView Sample (`examples/host_telemetry`)

Cross-platform Linux, macOS, and Windows system-tray / menu-bar hardware monitor demonstrating
Terrane's **quarantined C FFI + pure Z3-verified core** architecture:

- **`examples/host_telemetry/views/dashboard.html` & `views/partials/metrics.html`** (compile-time verified templates):
  - Compile-time verified HTML5 dashboard and partial sparkline grid using declarative `pave-action="export-csv"`, Light-DOM `<pave-copy>` / `<pave-hotkey>`, and `ext/pave/webview` (`desktop_app_runtime_tags` + `desktop_app_swap`).
- **`examples/host_telemetry/core.trn.v.md`** (`Only: alloc`, **zero `ffi`**, zero raw HTML/JS strings):
  - Hysteresis & cooldown threshold alerting FSM (`alert_eval`) mathematically proved flap-free in Z3.
  - Deterministic light/dark adaptive SVG area sparklines (`render_area_svg`) for CPU, RAM, GPU, and thermal.
  - Compact Win32/macOS/Linux tray tooltip formatter (`format_tray_tooltip`) and RFC 4180 CSV exporter (`export_csv_snapshot`).
- **`examples/host_telemetry/main.trn.v.md`** (`Only: alloc, io, clock, fs, ffi`, flagged `[UNVERIFIED TCB: ffi]`):
  - Thin Pave Desktop controller built on `ffi/pave_desktop/app` (`desktop_app_load_html`, 1 Hz `desktop_app_swap` / `desktop_app_set_text`, `desktop_app_action_name`, hide-to-tray, live OS theme sync, Save dialog, Keychain, and SQLite snapshots) into a single ~169 KB executable across Linux (`x86_64`/`arm64`), macOS (`arm64`), and Windows (`x86_64`).

## Quick Start

```bash
# Verify pure core (zero ffi) and native desktop shell
terrane verify examples/host_telemetry/core.trn.v.md
terrane verify examples/host_telemetry/main.trn.v.md

# Build and run a headless telemetry snapshot + SVG/CSV/SQLite export
terrane build examples/host_telemetry --native -o /tmp/host_telemetry
/tmp/host_telemetry \
  --export-svg /tmp/cpu.svg \
  --export-csv /tmp/telemetry.csv \
  --export-db  /tmp/telemetry.db

# Launch the native system tray + WebView popup (requires desktop session)
/tmp/host_telemetry --desktop

# Open native OS Save dialog to export CSV snapshot
/tmp/host_telemetry --save-dialog
```
