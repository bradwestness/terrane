# cli/plate/ios_bundle

Pure (`Only: alloc`) Pave Mobile iOS Xcode project, Apple `XCFramework` metadata, and Swift
`WKWebView` + POSIX C bridge generator for `terrane bundle --target ios-arm64`.

Emits a zero-CocoaPods, zero-SPM Xcode project (`<AppName>.xcodeproj/project.pbxproj`, `project.yml`,
`Resources/Info.plist`, `Resources/Assets.xcassets`, `Sources/{PaveMobileViewController.swift,PaveSysBridge.c,PaveBridgingHeader.h}`,
and `PaveApp.xcframework/` wrapping both `ios-arm64` device and `ios-arm64-simulator` slices):
- Runs the compiled Terrane static archive (`libpave_app.a`) **in-process** on a background
  `DispatchQueue` via `pave_ios_main(in_fd, out_fd, environ)` over private POSIX `pipe()`s
  (zero `fork`/`exec`, zero raw `svc #0x80` syscalls — 100% App Store compliant).
- Derives least-privilege `Info.plist` privacy usage descriptions (`NSCameraUsageDescription`,
  `NSLocationWhenInUseUsageDescription`, `NSMotionUsageDescription`, `NSFaceIDUsageDescription`)
  strictly from `## App`'s `Device:` capability list.
- Bridges `WKWebView` + `WKURLSchemeHandler` (`pave-media://local/<id>`), iOS Keychain Services,
  Face ID / Touch ID (`LAContext`), `CMMotionManager` (auto-paused on background), `CLLocationManager`,
  `UIImagePickerController`, and `PHPickerViewController` to `ffi/pave_mobile/*`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `ios_bundle_id(app_id: bytes) -> bytes`
Normalizes an `AppManifest.id` into a valid Apple reverse-DNS `CFBundleIdentifier` containing at
least two dot-separated segments (e.g. `"cc.westness.mobile-notes"` -> `"cc.westness.mobile-notes"`,
`"mobile_notes"` -> `"dev.terrane.mobile-notes"`).
- Given `len(app_id) <= 128`
- Returns `3 <= len(result) <= 160`

| app_id | returns |
| --- | --- |
| "cc.westness.mobile-notes" | "cc.westness.mobile-notes" |
| "mobile_notes" | "dev.terrane.mobile-notes" |
| "123_demo" | "dev.terrane.a123-demo" |
| "" | "dev.terrane.app" |

### `render_ios_info_plist(app_name: bytes, bundle_id: bytes, device_caps: bytes) -> bytes`
Renders `Resources/Info.plist` emitting **only** the Apple privacy usage description keys matching
`device_caps` (`camera`, `location`, `sensors`, `biometrics`), XML-escaped `CFBundleDisplayName`
and `CFBundleIdentifier`, `UILaunchScreen`, and `AppIcon`.
- Given `len(app_name) <= 128 and len(bundle_id) <= 160 and len(device_caps) <= 256`
- Returns `len(result) >= 128`

### `render_ios_xcframework_plist() -> bytes`
Renders `PaveApp.xcframework/Info.plist` declaring both `ios-arm64` (`iphoneos`) and
`ios-arm64-simulator` (`iphonesimulator`) static library slices.
- Returns `len(result) >= 128`

### `render_ios_header_h() -> bytes`
Renders `pave_app.h` declaring the C-ABI `pave_ios_main` entrypoint and `pave_ios_darwin_syscall`
POSIX bridge signature.
- Returns `len(result) >= 64`

### `render_ios_modulemap() -> bytes`
Renders `module.modulemap` exporting `PaveApp` for Swift/Clang module import.
- Returns `len(result) >= 32`

### `render_ios_bridging_header() -> bytes`
Renders `Sources/PaveBridgingHeader.h` bridging `pave_ios_main` into Swift (`Darwin.environ` is supplied by the iOS SDK).
- Returns `len(result) >= 64`

### `render_ios_sys_bridge_c() -> bytes`
Renders `Sources/PaveSysBridge.c` implementing `pave_ios_darwin_syscall` strictly over public
Apple `libSystem` POSIX APIs (zero `svc #0x80`).
- Returns `len(result) >= 256`

### `render_ios_view_controller_swift() -> bytes`
Renders `Sources/PaveMobileViewController.swift` (UIKit `AppDelegate` + `WKWebView` +
`WKURLSchemeHandler` + `DispatchQueue` `pipe()` host + Keychain/Face ID/sensors/location/camera).
- Returns `len(result) >= 512`

### `render_ios_appicon_json() -> bytes`
Renders `Resources/Assets.xcassets/AppIcon.appiconset/Contents.json` referencing `AppIcon-1024.png`.
- Returns `len(result) >= 64`

### `render_ios_project_yml(app_name: bytes, bundle_id: bytes) -> bytes`
Renders XcodeGen `project.yml` configured for iOS 16.0+ linking `PaveApp.xcframework`.
- Given `len(app_name) <= 128 and len(bundle_id) <= 160`
- Returns `len(result) >= 64`

### `render_ios_pbxproj(app_name: bytes, bundle_id: bytes) -> bytes`
Renders a ready-to-open Xcode `<AppName>.xcodeproj/project.pbxproj` linking `PaveApp.xcframework`,
`Sources/PaveSysBridge.c`, `Sources/PaveMobileViewController.swift`, `Resources/Info.plist`, and
`Resources/Assets.xcassets`.
- Given `len(app_name) <= 128 and len(bundle_id) <= 160`
- Returns `len(result) >= 512`
