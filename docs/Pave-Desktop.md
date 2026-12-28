# Pave Desktop & Pave Mobile

*Part of the [[Pave Application Framework Family|Pave-Web-Framework]] (see also the [Pave Family Overview](https://terrane.westness.cc/pave.html)).*

**Pave Desktop** extends Pave from the web onto **Linux, macOS, and Windows** desktops—without Electron, Node.js, or bundled Chromium. Applications share the exact same Z3-verified `Only: alloc` pure core and Pave HTML/SVG views, rendered inside the operating system's own WebView (`WebKitGTK`, `WKWebView`, `WebView2`) and wired to native system trays, light/dark chrome, notifications, file dialogs, and OS keychains through `plates/ffi/pave_desktop/` and the strictly quarantined `plates/ffi/*` boundary.

**Pave Mobile** is the third prong for **Android (Phase 1 shipped)** and **iOS (Phase 2 shipped)**, keeping mobile lifecycle and APIs cleanly separated from desktop window/tray abstractions under `plates/ffi/pave_mobile/` while reusing the exact same verified `Only: alloc` core, compile-time `views/*.html` templates, and `ext/pave/webview` bridge.

---

## Architecture: The Capability Seam

Terrane's compile-time `## Permissions` ceilings split every Pave Desktop application cleanly into two layers:

```text
  ┌──────────────────────────────────────────────────────────────────────┐
  │  Pave Desktop Shell (main.trn.v.md · Only: alloc, io, clock, fs, ffi)│
  │  plates/ffi/pave_desktop/app over quarantined plates/ffi/* bindings  │
  │  · WebKitGTK / WKWebView / Win32      · Bounded 16-slot Event Ring   │
  │  · D-Bus SNI / NSStatusBar / Win32    · OS Light/Dark Chrome Sync    │
  │  · Zero-HTTP WebView -> Terrane JS    · Notifications, Dialogs, Auth │
  └────────────────────────────────┬─────────────────────────────────────┘
                                   │  Capability Seam
  ┌────────────────────────────────▼─────────────────────────────────────┐
  │  Shared Verified Pure Core (core.trn.v.md · Only: alloc, zero ffi)   │
  │  · Z3-proved FSMs, validation & alerting (e.g. flap-free hysteresis) │
  │  · Pave HTML/SVG views, adaptive CSS tokens & flicker-free DOM diffs │
  │  · Deterministic simulation (std/sim) & RFC 4180 CSV / JSON codecs   │
  └──────────────────────────────────────────────────────────────────────┘
```

Because `plates/std/` and `plates/ext/` remain 100% `ffi`-free, web apps never inherit FFI risk, while desktop and future mobile shells (`plates/ffi/pave_desktop/` and `plates/ffi/pave_mobile/`) stay cleanly quarantined under `plates/ffi/`.

---

## Phases 1–3 (Shipped): Desktop Runtime, Event Ring, Tray, `## App` Manifest & Packaging CLI

All three phases of Pave Desktop are shipped under `plates/ffi/pave_desktop/`, `plates/ffi/`, `cli/plate/app_manifest`, and `terrane bundle` / `terrane install` / `terrane init --desktop` across Linux (`x86_64`/`aarch64`), macOS (`arm64`), and Windows (`x86_64`):

| Module | Permissions | Capabilities |
| :--- | :--- | :--- |
| **`ext/pave/webview`** | `Only: alloc` | Pure zero-FFI WebView view-controller bridge shared by Pave Desktop and Pave Mobile (`webview_runtime_tags`, declarative `pave-action` click/form dispatch, flicker-free `webview_swap_js` / `webview_swap_outer_js` / `webview_set_text_js` honoring `pave-preserve`, `webview_theme_js`, and `webview_action_name` / `webview_action_payload`, `65/65` proofs). |
| **`ffi/pave_desktop/app`** | `alloc, clock, ffi` | High-level desktop application controller runtime (`DesktopAppConfig`, `DesktopApp`, unified `desktop_app_poll_event` loop, `desktop_app_runtime_tags`, `desktop_app_swap` / `desktop_app_set_text` / `desktop_app_action_name`, hide-to-tray on close, live OS theme chrome sync, zero-HTTP WebView `pave-action` dispatch, notifications, Save dialogs, `352/352` proofs). |
| **`ffi/cabi`** | `alloc, ffi` | Dynamic loader, 0..16-arg C calls, and zero-RWX bounded 16-slot / 64-entry native event ring (`ffi_trampoline`, `ffi_poll_event`, including Windows slot-15 `WndProc` fast path, `111/111` proofs). |
| **`ffi/dbus_wire`** | `Only: alloc` | Pure Z3-verified D-Bus 1.0 little-endian wire codec (`457/457` proofs) and XDG Portal `color-scheme` / `SettingChanged` parser. |
| **`ffi/sni_wire`** | `Only: alloc` | Pure Z3-verified `org.kde.StatusNotifierItem` property/introspection marshaler and `com.canonical.dbusmenu` native tray menu codec (`233/233` proofs). |
| **`ffi/dbus`** | `alloc, fs, ffi` | Direct `AF_UNIX` session D-Bus client over `libc` (`276/276` proofs) with zero `libayatana-appindicator3` dependency. |
| **`ffi/tray`** | `alloc, fs, ffi` | Cross-platform system tray / menu-bar icon & menu (`StatusNotifierItem` + `DBusMenu` on GNOME/KDE/Waybar with AppIndicator/GTK3 fallback; `NSStatusBar` + click target on macOS; `Shell_NotifyIconA` + `WM_APP+1` on Windows) plus live XDG Portal theme subscription (`312/312` proofs). |
| **`ffi/webview`** | `alloc, ffi` | Native OS WebView window (`WebKitGTK` / `WKWebView` / Win32 `WndProc` + `DWMWA_USE_IMMERSIVE_DARK_MODE`) with hide-to-tray on close (`delete-event` / `windowShouldClose:` / `WM_CLOSE`), zero-HTTP `#pave:` JS action bridge, live dark/light chrome, and incremental `webview_eval_js` (`397/397` proofs). |
| **`ffi/notify`** | `alloc, ffi` | Native OS desktop notifications (`libnotify` / `NSUserNotification` / Win32 balloon/toast). |
| **`ffi/dialog`** | `alloc, ffi` | Native OS Open/Save file picker dialogs (GTK3 / `NSSavePanel` / Win32 `IFileDialog`). |
| **`ffi/keychain`** | `alloc, ffi` | OS credential storage (`libsecret` / macOS Keychain / Windows Credential Manager). |
| **`ffi/telemetry`** | `alloc, fs, ffi` | Cross-platform host CPU, RAM, GPU, and thermal telemetry sampling. |
| **`ffi/sqlite`** | `alloc, fs, ffi` | Optional native SQLite FFI binding (alongside zero-FFI embedded `ext/sqlite` Wasm AOT). |

> **Linux GLib/GObject hygiene:** `ffi/{keychain,notify,dialog,tray,webview}` intentionally keep Linux GLib/GObject shared libraries resident on `*_close` (while still destroying windows/notifications and clearing handle state) so `GQuark`/`GType` registrations remain intact across mixed `libsecret` + WebKitGTK sessions.

---

## Reference App: `examples/host_telemetry` (~169 KB Native Binary)

[`examples/host_telemetry`](https://github.com/bradwestness/terrane/tree/main/examples/host_telemetry) demonstrates the full Pave Desktop **Views + Controller + Verified Pure Core** architecture (zero raw HTML or JS strings inside `.trn`):

- **`views/dashboard.html` & `views/partials/metrics.html` (compile-time verified templates):**
  - Compiled by Terrane's `view_synth` template compiler into Z3-verified `host_telemetry/views/dashboard` and `host_telemetry/views/partials/metrics` modules with automatic HTML5 escaping and tag-balance checks.
  - Declarative `pave-action="export-csv"` button (inline Lucide SVG icon, zero inline `onclick`), Light-DOM `<pave-copy>` click-to-copy telemetry pill (`pave-preserve="true"`), `<pave-hotkey key="mod+e" action="pave" pave-action="export-csv">`, and single-tag `@raw(pave_runtime)` (`desktop_app_runtime_tags()`).
- **`core.trn.v.md` (`Only: alloc`, zero `ffi`):**
  - Z3-proved hysteresis + cooldown threshold alerting FSM (`alert_eval`, mathematically flap-free).
  - Adaptive light/dark SVG area sparklines (`render_area_svg`) for CPU, RAM, GPU, and thermals.
  - Tray tooltip formatter (`format_tray_tooltip`) and RFC 4180 CSV exporter (`export_csv_snapshot`).
- **`main.trn.v.md` (`Only: alloc, io, clock, fs, ffi`):**
  - Thin Pave Desktop controller built on `ffi/pave_desktop/app` (`desktop_app_load_html` on first load, 1 Hz partial swaps via `desktop_app_swap(app, "metrics", v_metrics::render(...))` + `desktop_app_set_text`, action routing via `desktop_app_action_name`, hide-to-tray on close, D-Bus SNI top-bar tray toggle/menu, live OS theme sync, Keychain, and SQLite snapshots in a single ~169 KB executable).
- **`tests/view_suite.trn.v.md` (`Only: alloc`):**
  - Pure unit tests verifying `views/dashboard.html`, `views/partials/metrics.html`, XSS escaping, `pave-action`, and `ext/pave/webview::webview_swap_js` with zero OS GUI required.

```bash
# Verify pure core (zero ffi) and Pave Desktop shell separately
terrane verify examples/host_telemetry/core.trn.v.md
terrane verify examples/host_telemetry/main.trn.v.md

# Build a single zero-Electron native binary
terrane build examples/host_telemetry --native -o /tmp/host_telemetry

# Headless snapshot + SVG / CSV / SQLite export
/tmp/host_telemetry \
  --export-svg /tmp/cpu.svg \
  --export-csv /tmp/telemetry.csv \
  --export-db  /tmp/telemetry.db

# Launch the desktop system tray + WebView window (requires desktop session)
/tmp/host_telemetry --desktop
```

---

## Declarative `## App` Manifest, Default Icons & Packaging CLI (Phase 3)

Declare desktop application metadata directly inside `_plate.trn.v.md` under `## App`:

```markdown
## App
- Id: `terrane-host-telemetry`
- Name: `Terrane Host Telemetry`
- Mode: `tray`
- Theme: `system`
- Window: `680x340`
- Categories: `System;Monitor;`
- SingleInstance: `true`
- Args: `--desktop`
```

Optional keys `Icon: assets/icon.svg` and `TrayIcon: assets/tray-symbolic.svg` override the built-in default Terrane tectonic Pave tile icons (interlocking emerald/cyan/indigo slabs split by Terrane's tilted amber-gold `T` fault seam, mask-free Adwaita/Freedesktop `#bebebe` symbolic tray SVG, and synthesized PNG/ICNS/ICO rasters).

```bash
# Scaffold a new Pave Desktop app (pure core + views/*.html + ffi/pave_desktop/app controller + ## App + unit tests)
terrane init my-desktop-app --desktop

# Package cross-platform desktop bundles from ## App
terrane bundle examples/host_telemetry --target linux-x86_64 -o dist/linux
terrane bundle examples/host_telemetry --target macos-arm64  -o dist/macos
terrane bundle examples/host_telemetry --target windows-x86_64 -o dist/windows

# Build and install natively on the current OS (atomic binary swap + icons + desktop entry)
terrane install examples/host_telemetry
```

- **Linux:** `bin/<id>`, `share/applications/<id>.desktop` (`StartupWMClass=<id>`, `Icon=<id>`), `share/icons/hicolor/scalable/apps/<id>.svg`, and `share/icons/hicolor/symbolic/apps/<id>-symbolic.svg` (`terrane install` installs into `~/.local` / `$XDG_DATA_HOME` with atomic `.new` rename and icon cache refresh).
- **macOS:** `<Name>.app/Contents/{MacOS/<id>,Info.plist,Resources/<id>.icns,<id>.svg,<id>-symbolic.svg}` (`CFBundleIconFile` pointing to synthesized `128x128` + `64x64` PNG-backed `.icns` for Finder/Dock, `NSRequiresAquaSystemAppearance=false` for live dark/light mode, `LSUIElement=true` when `Mode: tray`, installed into `~/Applications`).
- **Windows:** `<id>.exe` with an embedded PE32+ `.rsrc` resource section (`RT_ICON` 64×64 HiDPI PNG + `RT_GROUP_ICON` + `RT_MANIFEST` `PerMonitorV2` DPI awareness & `asInvoker`), plus side-by-side `<id>.exe.manifest`, `<id>.ico`, and `<id>.svg` (installed into `%LOCALAPPDATA%\Programs\<id>`).

---

## Pave Mobile Phase 1 (Shipped): TLV Command-Buffer Runtime & Android Bundle CLI

**Pave Mobile Phase 1** is shipped under `plates/ffi/pave_mobile/`, `cli/plate/android_bundle`, `terrane bundle --target android-arm64`, and the reference sample [`examples/mobile_notes`](https://github.com/bradwestness/terrane/tree/main/examples/mobile_notes) — zero React Native, zero Flutter, zero Node.js, zero Android NDK, and zero third-party Android dependencies:

| Module | Permissions | Capabilities |
| :--- | :--- | :--- |
| **`ffi/pave_mobile/app`** | `Only: alloc` | Pure, Z3-verified (`280/280` proofs, `10` scenarios) binary TLV command-buffer protocol and controller API (`MobileEvent`, `MobileApp`, `mobile_app_load_html`, `mobile_app_swap` / `mobile_app_set_text` via `ext/pave/webview`, `mobile_app_sync_theme`, `mobile_app_haptic`, `mobile_app_share`, `mobile_app_notify`, allowlist-validated `mobile_app_open_url`, `mobile_app_status_bar`, `mobile_app_secure_set`, `mobile_app_biometric_auth`, `mobile_app_take_commands`, Base64 stdio framing, and batch inspection helpers). |
| **`ffi/pave_mobile/device`** | `Only: alloc` | Orientation lock & rotation events, keep-screen-awake, camera torch, clipboard write, and network connectivity events (`55/55` proofs). |
| **`ffi/pave_mobile/sensors`** | `Only: alloc` | Lifecycle-managed throttled accelerometer/gyro/magnetometer/orientation subscriptions (`>= 50 ms` floor, auto-paused in `onPause()`) and fixed-point microdegree GPS fixes (`112/112` proofs). |
| **`ffi/pave_mobile/media`** | `Only: alloc` | Correlated camera capture & OS photo picker requests plus sanitized zero-Base64 `https://pave.local/media/<id>` WebView URLs (`80/80` proofs). |
| **`ffi/pave_mobile/storage`** | `Only: alloc` | Correlated secure storage read/delete (`secure_get`, `secure_delete`, `MOBILE_EVENT_SECURE_VALUE`) and typed `MOBILE_EVENT_PERM_DENIED` decoders (`103/103` proofs). |
| **`cli/plate/android_bundle`** | `Only: alloc` | Pure, Z3-verified (`110/110` proofs, `6` scenarios) Android Gradle project, `PaveNative.kt`, and Kotlin `MainActivity.kt` generator loading the 16 KB page-aligned ELF64 `ET_DYN` JNI shared library (`libpave_app.so`) in-process via `PaveNative.runCore(inFd, outFd, envFd)` (`useLegacyPackaging = false`, zero `ProcessBuilder`), backing `secure_storage` with Android Keystore `EncryptedSharedPreferences` (`AES256_SIV` / `AES256_GCM`), deriving least-privilege `AndroidManifest.xml` permissions strictly from `## App`'s `- Device:` declaration, serving `https://pave.local/media/<id>` via `shouldInterceptRequest`, and auto-pausing sensors on background. |

Declare mobile hardware permissions once in `_plate.trn.v.md` under `## App`:

```markdown
## App
- Id: `cc.westness.mobile-notes`
- Name: `Pave Mobile Notes`
- Theme: `system`
- Device: `haptics, camera, sensors, location`
```

`terrane bundle --target android-arm64` emits **only** the matching Android `<uses-permission>` entries (`VIBRATE`, `CAMERA`, `ACCESS_FINE_LOCATION` / `ACCESS_COARSE_LOCATION`) — omitting undeclared permissions like `POST_NOTIFICATIONS` or `USE_BIOMETRIC`.

### Durable Persistence Across Deploys & App Updates (`ext/pave/storage` + `ext/sqlite/migrate`)

Across Pave Web, Pave Desktop, and Pave Mobile, apps resolve their persistent storage directory via `ext/pave/storage::ensure_app_data_dir(app_id)` (checking `PAVE_DATA_DIR` first, then Linux `$XDG_DATA_HOME`/`~/.local/share`, macOS `~/Library/Application Support`, Windows `%LOCALAPPDATA%`, or `./data/<slug>` — never `.terrane/`):
- **Android:** `MainActivity.kt` passes `PAVE_DATA_DIR = filesDir.absolutePath` over the private JNI `envFd` pipe to `PaveNative.runCore(inFd, outFd, envFd)`, stores captured photos in `filesDir/pave_media` (surviving cache eviction and APK updates), backs `CMD_SECURE_SET`/`GET`/`DELETE` with Android Keystore `EncryptedSharedPreferences` (`androidx.security:security-crypto`), and closes the input pipe + joins the core thread cleanly on `onDestroy()` for safe SQLite shutdown.
- **SQLite lifecycle:** Open DBs with `ext/sqlite/migrate::configure_production` + versioned `apply_migration`, call `checkpoint_wal(db)` on `MOBILE_EVENT_PAUSE`, and call `checkpoint_and_close(db)` on shutdown (`examples/mobile_notes/store.trn.v.md` & `examples/notes/_plate.trn.v.md`).

### Reference App: `examples/mobile_notes` (~68 KB ARM64 Core, ~914 KB Debug APK)

[`examples/mobile_notes`](https://github.com/bradwestness/terrane/tree/main/examples/mobile_notes) pairs compile-time verified mobile-first `views/index.html` + `views/partials/{notes_list,note_item}.html` (`viewport-fit=cover`, `env(safe-area-inset-*)`, Lucide SVG icons, `<form pave-action="add">`, `<pave-copy>`) with a Z3-verified `Only: alloc` notes store (`core.trn.v.md`, `166/166` proofs) and pure controller (`controller.trn.v.md`, `146/146` proofs):

```bash
# 0. Or scaffold a brand-new Pave Mobile app (Android + iOS ready) in one command
terrane init my_mobile_app --mobile
cd my_mobile_app && terrane verify . && terrane test . && terrane run . -- --selftest

# 1. Verify and run zero-device controller + view + TLV unit tests (no emulator required)
terrane verify plates/ffi/pave_mobile/app.trn.v.md
terrane verify examples/mobile_notes
terrane test plates/ffi/pave_mobile
terrane test examples/mobile_notes

# 2. Bundle into a ready-to-build Android Gradle project (16 KB page-aligned arm64-v8a + x86_64 JNI .so + PaveNative.kt + EncryptedSharedPreferences)
terrane bundle examples/mobile_notes --target android-arm64 -o dist/android

# 3. Build an installable Android APK (zero NDK)
(cd dist/android && gradle assembleDebug)
```

## Pave Mobile Phase 2 (Shipped): App-Store-Clean iOS `ios-arm64` `XCFramework`, Swift `WKWebView` Shell & Custom Shell Overlays

**Pave Mobile Phase 2** brings full native **iOS (`--target ios-arm64`)** bundling to Terrane — with **zero CocoaPods, zero SwiftPM packages, zero LLVM/Xcode toolchain required to cross-compile the Terrane archive from Linux/macOS/Windows, and zero raw `svc #0x80` syscalls** (100% Apple App Store compliant):

| Component | Permissions | Capabilities |
| :--- | :--- | :--- |
| **`native/common/macho` & `native/arm64_macho/emit`** | `Only: alloc` | Emits relocatable 64-bit ARM64 `MH_OBJECT` (`pave_app.o`) + BSD `ar` static archive (`libpave_app.a` with `__.SYMDEF SORTED`) exporting C-ABI `_pave_ios_main(in_fd, out_fd, envp)` and rewriting every Darwin `svc #0x80` instruction in-place into `BL _trn_ios_svc -> _pave_ios_darwin_syscall` (including embedded AOT SQLite 3.55.0!). Supports zero-recompile `LC_BUILD_VERSION` patching (`PLATFORM_IOS = 2` -> `PLATFORM_IOSSIMULATOR = 7`) for dual-slice `XCFramework` output. |
| **`cli/plate/ios_bundle`** | `Only: alloc` | Pure, Z3-verified (`179/179` proofs) Xcode project, `PaveApp.xcframework/Info.plist`, `pave_app.h`, `module.modulemap`, `PaveSysBridge.c` (public Apple `libSystem` POSIX bridge: `read`/`write`/`open`/`mmap`/`pread`/`pwrite`/`arc4random_buf`/`clock_gettime`/`fcntl`/etc., zero `svc #0x80`), and `PaveMobileViewController.swift` (`WKWebView` + `pave-media://local/<id>` `WKURLSchemeHandler` + `DispatchQueue` `pipe()` host + Keychain + Face ID `LAContext` + auto-paused `CMMotionManager` + `CLLocationManager` + `UIImagePickerController`/`PHPickerViewController`) generator. |
| **`cli/plate/desktop_rsrc::default_pave_icon_ios_png`** | `Only: alloc` | Synthesizes a crisp opaque `1024×1024` RGB PNG (`color_type = 2`, zero alpha channel, PNG `Sub`/`Up` filtered) of the Terrane tectonic Pave tile for `Resources/Assets.xcassets/AppIcon.appiconset` — accepted cleanly by Xcode `actool` and Apple App Store Connect with zero warnings. |

```bash
# Bundle into a ready-to-open iOS Xcode project + dual-slice PaveApp.xcframework (works from Linux, macOS, or Windows)
terrane bundle examples/mobile_notes --target ios-arm64 -o dist/ios

# Build on macOS with Xcode (iOS Simulator or iOS Device)
xcodebuild -project "dist/ios/Pave Mobile Notes.xcodeproj" \
  -target PaveMobileApp -sdk iphonesimulator ARCHS=arm64 CODE_SIGNING_ALLOWED=NO build
```

- **Least-privilege `Info.plist`:** `terrane bundle --target ios-arm64` emits **only** the Apple privacy usage descriptions matching `## App`'s `Device:` list (`NSCameraUsageDescription`/`NSPhotoLibraryUsageDescription` for `camera`/`torch`, `NSLocationWhenInUseUsageDescription` for `location`, `NSMotionUsageDescription` for `sensors`, `NSFaceIDUsageDescription` for `biometrics`).
- **Durable iOS persistence:** `PaveMobileViewController.swift` sets `PAVE_DATA_DIR` to `Application Support/<bundle-id>` (persisting SQLite databases and `pave_media/*.jpg` across TestFlight/App Store updates).
- **Framework-agnostic custom mobile shells (`- AndroidShell:` / `- IosShell:`):** Point `- AndroidShell:` or `- IosShell:` in `_plate.trn.v.md`'s `## App` block at a local directory inside your Plate (or drop overrides in `android/` / `ios/`) to supply your own SwiftUI, Jetpack Compose, Metal, or Vulkan shell files while keeping Terrane's `XCFramework` / `jniLibs` build and `terrane bundle` workflow untouched.
- **In-Process Android JNI & `terrane init --mobile` (Shipped):** Both `arm64-v8a` and `x86_64` `libpave_app.so` binaries are emitted directly by Terrane as zero-NDK, zero-`DT_NEEDED`, 16 KB page-aligned ELF64 `ET_DYN` shared libraries exporting `Java_dev_terrane_pave_PaveNative_runCore` (no `ProcessBuilder`, no `useLegacyPackaging = true`), paired with Android Keystore `EncryptedSharedPreferences` and one-command `terrane init <name> --mobile` scaffolding.

---

**See also:** [[Pave Framework Overview & Web Guide|Pave-Web-Framework]] · [[XML, Testcontainers, Bench & FFI|Ext-XML-Testcontainers-Bench-and-FFI]] · [Pave Family Monograph](https://terrane.westness.cc/pave.html)
