# cli/plate/android_bundle

Pure (`Only: alloc`) Pave Mobile Android Gradle project and Kotlin WebView shell generator for
`terrane bundle --target android-arm64`.

Emits a zero-NDK Android Studio / Gradle project embedding the compiled Terrane core as
16 KB page-aligned ELF64 `ET_DYN` JNI shared libraries (`jniLibs/arm64-v8a/libpave_app.so` +
`jniLibs/x86_64/libpave_app.so`) loaded in-process via `PaveNative.runCore(inFd, outFd, envFd)`
inside a thin Kotlin `MainActivity` + `WebView` (`PaveAndroid` `JavascriptInterface`) speaking
the Z3-verified `ffi/pave_mobile/*` Base64-framed binary TLV protocol over private pipes, with:
- Android Keystore-backed `EncryptedSharedPreferences` (`AES256_GCM` / `AES256_SIV`) for `secure_storage`.
- Least-privilege `AndroidManifest.xml` permissions derived strictly from `## App`'s `Device:` list.
- Automatic Android runtime permission prompts returning typed `MOBILE_EVENT_PERM_DENIED` on refusal.
- Zero-Base64 media serving at `https://pave.local/media/<id>` via `WebViewClient.shouldInterceptRequest`.
- Lifecycle-managed `SensorManager` that automatically unregisters sensors in `onPause()` and re-subscribes in `onResume()`.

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

### `android_package_id(app_id: bytes) -> bytes`
Normalizes an `AppManifest.id` into a valid lowercase dotted Android application/package ID
containing at least two segments (e.g. `"cc.westness.mobile-notes"` -> `"cc.westness.mobile_notes"`,
`"demo"` -> `"dev.terrane.demo"`).
- Given `len(app_id) <= 128`
- Returns `3 <= len(result) <= 160`

| app_id | returns |
| --- | --- |
| "cc.westness.mobile-notes" | "cc.westness.mobile_notes" |
| "mobile_notes" | "dev.terrane.mobile_notes" |
| "123-demo" | "dev.terrane.a123_demo" |
| "" | "dev.terrane.app" |

### `android_package_path(pkg_id: bytes) -> bytes`
Converts a dotted Android package ID into a forward-slash directory path for `src/main/java/`.
- Given `len(pkg_id) <= 160`
- Returns `len(result) == len(pkg_id)`

| pkg_id | returns |
| --- | --- |
| "cc.westness.mobile_notes" | "cc/westness/mobile_notes" |
| "dev.terrane.app" | "dev/terrane/app" |

### `render_android_settings_gradle(pkg_id: bytes) -> bytes`
Renders `settings.gradle.kts` configuring Google/MavenCentral plugin repositories and `:app`.
- Given `len(pkg_id) <= 160`
- Returns `len(result) >= 64`

### `render_android_root_build_gradle() -> bytes`
Renders root `build.gradle.kts` declaring the Android Application Gradle Plugin (`9.5.3`).
- Returns `len(result) >= 32`

### `render_android_gradle_properties() -> bytes`
Renders `gradle.properties` with sane JVM heap and non-transitive R settings.
- Returns `len(result) >= 32`

### `render_android_app_build_gradle(pkg_id: bytes) -> bytes`
Renders `app/build.gradle.kts` (`compileSdk = 36`, `minSdk = 26`, `targetSdk = 36`,
`jniLibs.useLegacyPackaging = false` for 16 KB page-aligned direct JNI loading, and
`androidx.security:security-crypto` for Android Keystore-backed `EncryptedSharedPreferences`).
- Given `len(pkg_id) <= 160`
- Returns `len(result) >= 128`

### `render_android_pave_native_kt() -> bytes`
Renders `app/src/main/java/dev/terrane/pave/PaveNative.kt` declaring `System.loadLibrary("pave_app")`
and `@JvmStatic external fun runCore(inFd: Int, outFd: Int, envFd: Int): Int`.
- Returns `len(result) >= 64`

### `render_android_manifest_xml(app_name: bytes, device_caps: bytes) -> bytes`
Renders `app/src/main/AndroidManifest.xml` emitting **only** the `<uses-permission>` /
`<uses-feature>` entries declared in `device_caps` (`haptics`, `notifications`, `camera`, `torch`,
`location`, `biometrics`), launcher icon `@mipmap/ic_launcher`, XML-escaped `android:label`, and
`MainActivity` configuration-change forwarding (`orientation|screenSize|uiMode|keyboardHidden`).
- Given `len(app_name) <= 128 and len(device_caps) <= 256`
- Returns `len(result) >= 128`

### `render_android_main_activity_kt(pkg_id: bytes) -> bytes`
Renders the thin Kotlin `MainActivity.kt` hosting Android `WebView` + `PaveAndroid`
`JavascriptInterface`, `https://pave.local/media/<id>` local cache serving, automatic runtime
permission handling, auto-paused `SensorManager`, and full `ffi/pave_mobile/*` TLV command
execution (`CMD_LOAD_HTML`..`CMD_PICK_PHOTO`).
- Given `len(pkg_id) <= 160`
- Returns `len(result) >= 512`
