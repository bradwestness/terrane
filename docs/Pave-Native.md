# Pave Native (Desktop) & Pave Mobile

*Part of the [[Pave Application Framework Family|Pave-Web-Framework]] (see also the [Pave Family Overview](https://terrane.westness.cc/pave.html)).*

**Pave Native** extends Pave from the web onto **Linux, macOS, and Windows** desktops—without Electron, Node.js, or bundled Chromium. Applications share the exact same Z3-verified `Only: alloc` pure core and Pave HTML/SVG views, rendered inside the operating system's own WebView (`WebKitGTK`, `WKWebView`, `WebView2`) and wired to native system trays, light/dark chrome, notifications, file dialogs, and OS keychains through a strictly quarantined `plates/ffi/*` boundary.

**Pave Mobile** is the planned third prong for **iOS and Android**, keeping mobile lifecycle and APIs cleanly separated from desktop window/tray abstractions while reusing the same verified `Only: alloc` core.

---

## Architecture: The Capability Seam

Terrane's compile-time `## Permissions` ceilings split every Pave Native application cleanly into two layers:

```text
  ┌─────────────────────────────────────────────────────────────────────┐
  │  Native Desktop Shell (main.trn.v.md · Only: alloc, io, clock, fs, ffi) │
  │  Quarantined plates/ffi/* bindings (flagged [UNVERIFIED TCB: ffi])  │
  │  · WebKitGTK / WKWebView / WebView2   · D-Bus SNI / NSStatusBar / Win32 │
  │  · OS Light/Dark Theme Sync           · Notifications, Dialogs, Keychain│
  └────────────────────────────────┬────────────────────────────────────┘
                                   │  Capability Seam
  ┌────────────────────────────────▼────────────────────────────────────┐
  │  Shared Verified Pure Core (core.trn.v.md · Only: alloc, zero ffi)  │
  │  · Z3-proved FSMs, validation & alerting (e.g. flap-free hysteresis)│
  │  · Pave HTML/SVG views, adaptive CSS tokens & flicker-free DOM diffs│
  │  · Deterministic simulation (std/sim) & RFC 4180 CSV / JSON codecs  │
  └─────────────────────────────────────────────────────────────────────┘
```

Because `plates/ext/pave/` remains 100% `ffi`-free, web apps never inherit native FFI risk, while desktop shells can only call C libraries explicitly listed under `plates/ffi/`.

---

## Phase 1 (Shipped): Native Tray, Live Theme Sync & WebViews

All Phase 1 desktop primitives are shipped under `plates/ffi/` and proved end-to-end across Linux (`x86_64`/`aarch64`), macOS (`arm64`), and Windows (`x86_64`):

| Module | Permissions | Capabilities |
| :--- | :--- | :--- |
| **`ffi/dbus_wire`** | `Only: alloc` | Pure Z3-verified D-Bus 1.0 little-endian wire codec (`457/457` proofs) and XDG Portal `color-scheme` / `SettingChanged` parser. |
| **`ffi/sni_wire`** | `Only: alloc` | Pure Z3-verified `org.kde.StatusNotifierItem` property/introspection marshaler and `com.canonical.dbusmenu` native tray menu codec (`203/203` proofs). |
| **`ffi/dbus`** | `alloc, fs, ffi` | Direct `AF_UNIX` session D-Bus client over `libc` (`267/267` proofs) with zero `libayatana-appindicator3` dependency. |
| **`ffi/tray`** | `alloc, fs, ffi` | Cross-platform system tray / menu-bar icon & menu (`StatusNotifierItem` + `DBusMenu` on GNOME/KDE/Waybar with AppIndicator/GTK3 fallback; `NSStatusBar` on macOS; `Shell_NotifyIconW` on Windows) plus live XDG Portal light/dark theme subscription (`299/299` proofs). |
| **`ffi/webview`** | `alloc, ffi` | Native OS WebView window (`WebKitGTK` / `WKWebView` / `WebView2`) with `webview_set_app_id`, `webview_set_icon_name`, `webview_set_dark_theme` (`gtk-application-prefer-dark-theme` + `webkit_web_view_set_background_color` on Linux; `NSAppearance` on macOS), `webview_set_visible`, and incremental `webview_eval_js` (`243/243` proofs). |
| **`ffi/notify`** | `alloc, ffi` | Native OS desktop notifications (`libnotify` / `NSUserNotification` / Win32 balloon/toast). |
| **`ffi/dialog`** | `alloc, ffi` | Native OS Open/Save file picker dialogs (GTK3 / `NSSavePanel` / Win32 `IFileDialog`). |
| **`ffi/keychain`** | `alloc, ffi` | OS credential storage (`libsecret` / macOS Keychain / Windows Credential Manager). |
| **`ffi/telemetry`** | `alloc, fs, ffi` | Cross-platform host CPU, RAM, GPU, and thermal telemetry sampling. |
| **`ffi/sqlite`** | `alloc, fs, ffi` | Optional native SQLite FFI binding (alongside zero-FFI embedded `ext/sqlite` Wasm AOT). |

> **Linux GLib/GObject hygiene:** `ffi/{keychain,notify,dialog,tray,webview}` intentionally keep Linux GLib/GObject shared libraries resident on `*_close` (while still destroying windows/notifications and clearing handle state) so `GQuark`/`GType` registrations remain intact across mixed `libsecret` + WebKitGTK sessions.

---

## Reference App: `examples/host_telemetry` (~134 KB Native Binary)

[`examples/host_telemetry`](https://github.com/bradwestness/terrane/tree/main/examples/host_telemetry) demonstrates the full Pave Native Phase 1 architecture:

- **`core.trn.v.md` (`Only: alloc`, zero `ffi`):**
  - Z3-proved hysteresis + cooldown threshold alerting FSM (`alert_eval`, mathematically flap-free).
  - Adaptive light/dark SVG area sparklines (`render_area_svg`) for CPU, RAM, GPU, and thermals.
  - Self-contained Pave HTML desktop WebView dashboard (`render_dashboard_html`) plus flicker-free 1 Hz incremental DOM/SVG patching (`render_dashboard_patch_js` via `webview_eval_js`).
  - Tray tooltip formatter (`format_tray_tooltip`) and RFC 4180 CSV exporter (`export_csv_snapshot`).
- **`main.trn.v.md` (`Only: alloc, io, clock, fs, ffi`):**
  - Wires `ffi/tray` (Show / Hide Dashboard, Export CSV..., Quit + live XDG Portal light/dark theme sync), `ffi/webview`, `ffi/notify`, `ffi/dialog`, `ffi/keychain`, and `ffi/sqlite` into a single standalone ~134 KB executable.

```bash
# Verify pure core (zero ffi) and desktop shell separately
terrane verify examples/host_telemetry/core.trn.v.md
terrane verify examples/host_telemetry/main.trn.v.md

# Build a single zero-Electron native binary
terrane build examples/host_telemetry --native -o /tmp/host_telemetry

# Headless snapshot + SVG / CSV / SQLite export
/tmp/host_telemetry \
  --export-svg /tmp/cpu.svg \
  --export-csv /tmp/telemetry.csv \
  --export-db  /tmp/telemetry.db

# Launch the native system tray + WebView window (requires desktop session)
/tmp/host_telemetry --desktop
```

---

## Roadmap: Pave Native Phases 2–3 & Pave Mobile

Tracked in [`ROADMAP.md`](https://github.com/bradwestness/terrane/blob/main/ROADMAP.md):

- **Pave Native Phase 2 — Bounded FFI Event Ring & `ext/pave_native` Runtime:** Non-re-entrant fixed-slot C event-ring trampoline across all 4 native targets enabling hide-to-tray on window close, bidirectional WebView-to-Terrane actions, macOS `NSStatusItem`/`NSMenu` callbacks, Windows native `WndProc` + embedded WebView2 + `DWMWA_USE_IMMERSIVE_DARK_MODE`, and a high-level `ext/pave_native` app loop.
- **Pave Native Phase 3 — Declarative `## App` Manifest & Packaging CLI:** `## App` section in `_plate.trn.v.md` (`Id`, `Name`, `Icon`, `TrayIcon`, `Mode: tray|window`, `Theme: system|dark|light`, `Window`, `Categories`, `SingleInstance`), `terrane bundle` / `terrane install` (Linux `.desktop` + hicolor SVG/symbolic icons, macOS `.app` + `Info.plist`/`.icns`, Windows PE `.rsrc` `.ico`/manifest), and `terrane init --native`.
- **Pave Mobile (iOS & Android):** Compiles the exact same Z3-verified `Only: alloc` core and Pave HTML/SVG views into `android-arm64` shared libraries (`libapp.so` hosted by a thin Kotlin `WebView`/Compose shell) and `ios-arm64` static archives (`libapp.a` hosted by a thin Swift `WKWebView` shell), with dedicated mobile lifecycle, safe areas, haptics, biometrics, share sheet, and push notifications.

---

**See also:** [[Pave Framework Overview & Web Guide|Pave-Web-Framework]] · [[XML, Testcontainers, Bench & FFI|Ext-XML-Testcontainers-Bench-and-FFI]] · [Pave Family Monograph](https://terrane.westness.cc/pave.html)
