# cli/plate/app_manifest

Pure `## App` desktop application manifest parser, built-in default Pave SVG/ICO icon assets,
and cross-platform desktop bundle metadata emitters (Freedesktop `.desktop`, macOS `Info.plist`,
and Windows side-by-side `.exe.manifest`) for `terrane bundle` and `terrane install`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,500,000
- Overflow: checked

## Behavior

### `default_pave_icon_svg() -> bytes`

Returns the built-in default Terrane tectonic Pave tile SVG app icon (interlocking emerald, cyan,
and indigo slabs split by Terrane's tilted amber-gold `T` fault seam), used automatically when
`## App` omits `Icon`.

- Returns `len(result) >= 64`

### `default_pave_tray_symbolic_svg() -> bytes`

Returns the built-in monochrome symbolic tray SVG icon (`16x16`, Adwaita/Freedesktop `#bebebe`
mask-free recolorable tectonic `T`-seam tile), used automatically when `## App` omits `TrayIcon`.

- Returns `len(result) >= 64`

### `default_pave_icon_ico() -> bytes`

Synthesizes a valid `16x16` 32-bit BGRA Windows `.ico` matching the default Terrane tectonic Pave
tile icon (`1150` bytes: `ICONDIR` + `ICONDIRENTRY` + `BITMAPINFOHEADER` + BGRA pixels + AND mask).

- Returns `len(result) == 1150`

### `parse_app_manifest(spec_src: bytes, fallback_slug: bytes) -> AppManifest`

Parses the optional `## App` section of a `_plate.trn.v.md` manifest (`Id`, `Name`, `Icon`,
`TrayIcon`, `Mode`, `Theme`, `Window`, `Categories`, `SingleInstance`, `Args`, `Device`,
`AndroidShell`, `IosShell`), sanitizing identifiers and single-line values and filling clean
defaults from `fallback_slug`.

- Given `len(spec_src) <= 1048576 and len(fallback_slug) <= 128`
- Unchecked: `parses ## App bullets into an AppManifest record with sanitized fields`

### `parse_app_id(spec_src: bytes, fallback_slug: bytes) -> bytes`

Convenience wrapper returning the sanitized `AppManifest.id` parsed from `spec_src`.

- Given `len(spec_src) <= 1048576 and len(fallback_slug) <= 128`

| spec_src | fallback_slug | returns |
| --- | --- | --- |
| "# demo\n## App\n- Id: terrane-host-telemetry\n- Name: Host Telemetry\n" | "host_telemetry" | "terrane-host-telemetry" |
| "# demo\n## Permissions\n- Only: alloc\n" | "my_app" | "my_app" |
| "# demo\n## App\n- Id: ../bad/id\n" | "safe-app" | "badid" |

### `parse_app_name(spec_src: bytes, fallback_slug: bytes) -> bytes`

Convenience wrapper returning `AppManifest.name` parsed from `spec_src`.

- Given `len(spec_src) <= 1048576 and len(fallback_slug) <= 128`

| spec_src | fallback_slug | returns |
| --- | --- | --- |
| "# demo\n## App\n- Name: `Terrane Host Telemetry`\n" | "host_telemetry" | "Terrane Host Telemetry" |
| "# demo\n" | "demo_app" | "demo_app" |

### `parse_app_mode(spec_src: bytes) -> bytes`

Convenience wrapper returning normalized `AppManifest.mode` (`"tray"` or `"window"`).

- Given `len(spec_src) <= 1048576`

| spec_src | returns |
| --- | --- |
| "# demo\n## App\n- Mode: tray\n" | "tray" |
| "# demo\n## App\n- Mode: window\n" | "window" |
| "# demo\n" | "window" |

### `parse_app_window_w(spec_src: bytes) -> int`

Convenience wrapper returning parsed window width (`200..=3840`, default `800`).

- Given `len(spec_src) <= 1048576`
- Returns `200 <= result <= 3840`

| spec_src | returns |
| --- | --- |
| "# demo\n## App\n- Window: 680x340\n" | 680 |
| "# demo\n" | 800 |

### `parse_app_window_h(spec_src: bytes) -> int`

Convenience wrapper returning parsed window height (`200..=3840`, default `600`).

- Given `len(spec_src) <= 1048576`
- Returns `200 <= result <= 3840`

| spec_src | returns |
| --- | --- |
| "# demo\n## App\n- Window: 680x340\n" | 340 |
| "# demo\n" | 600 |

### `parse_app_device_caps(spec_src: bytes) -> bytes`

Convenience wrapper returning normalized comma-separated `AppManifest.device_caps` parsed from
`## App`'s `- Device:` bullet (lowercase ASCII tokens, empty when omitted).

- Given `len(spec_src) <= 1048576`
- Returns `len(result) <= 256`

| spec_src | returns |
| --- | --- |
| "# demo\n## App\n- Device: `haptics, Camera, sensors, location`\n" | "haptics,camera,sensors,location" |
| "# demo\n## App\n- Id: demo\n" | "" |

### `app_has_device_cap(device_caps: bytes, cap: bytes) -> bool`

Returns `true` iff exact comma-delimited capability token `cap` is present in normalized
`device_caps`.

- Given `len(device_caps) <= 256 and len(cap) <= 64`

| device_caps | cap | returns |
| --- | --- | --- |
| "haptics,camera,sensors" | "camera" | true |
| "haptics,camera,sensors" | "cam" | false |
| "haptics,camera,sensors" | "location" | false |
| "" | "haptics" | false |

### `render_linux_desktop_entry(m: AppManifest, exec_path: bytes) -> bytes`

Renders a Freedesktop `.desktop` launcher entry (`Type=Application`, `Name`, `Exec`, `Icon`,
`Categories`, `StartupWMClass`, `Terminal=false`, `StartupNotify=true`).

- Given `len(exec_path) <= 1024`
- Returns `len(result) >= 32`
- Unchecked: `formats Freedesktop .desktop text from AppManifest fields`

### `render_macos_info_plist(m: AppManifest, bin_name: bytes) -> bytes`

Renders a valid macOS `Info.plist` XML bundle manifest (`CFBundleIdentifier`, `CFBundleName`,
`CFBundleExecutable`, `NSHighResolutionCapable`, `NSRequiresAquaSystemAppearance=false`, and
`LSUIElement=true` for `Mode: tray`).

- Given `len(bin_name) <= 256`
- Returns `len(result) >= 64`
- Unchecked: `formats XML-escaped Apple Info.plist from AppManifest fields`

### `render_windows_exe_manifest(m: AppManifest) -> bytes`

Renders a Windows side-by-side `.exe.manifest` enabling `PerMonitorV2` DPI awareness, Windows
10/11 compatibility, Common Controls v6, and `asInvoker` execution level.

- Returns `len(result) >= 64`
- Unchecked: `formats XML-escaped Windows application manifest from AppManifest fields`
