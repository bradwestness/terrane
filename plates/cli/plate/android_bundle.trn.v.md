# cli/plate/android_bundle

Pure (`Only: alloc`) Pave Mobile Android Gradle project and Kotlin WebView shell generator for
`terrane bundle --target android-arm64`.

Emits a zero-NDK, zero-external-dependency Android Studio / Gradle project wrapping the compiled
Terrane binary (`jniLibs/arm64-v8a/libpave_app.so` + `jniLibs/x86_64/libpave_app.so`) inside a
thin Kotlin `MainActivity` + `WebView` (`PaveAndroid` `JavascriptInterface`) speaking the
Z3-verified `ffi/pave_mobile/app` Base64-framed binary TLV protocol over stdin/stdout.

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
`jniLibs.useLegacyPackaging = true`, zero external dependencies).
- Given `len(pkg_id) <= 160`
- Returns `len(result) >= 128`

### `render_android_manifest_xml(app_name: bytes) -> bytes`
Renders `app/src/main/AndroidManifest.xml` with launcher icon `@mipmap/ic_launcher`, XML-escaped
`android:label`, and `MainActivity` configuration-change forwarding
(`orientation|screenSize|uiMode|keyboardHidden`).
- Given `len(app_name) <= 128`
- Returns `len(result) >= 128`

### `render_android_main_activity_kt(pkg_id: bytes) -> bytes`
Renders the thin Kotlin `MainActivity.kt` hosting Android `WebView` + `PaveAndroid`
`JavascriptInterface` and executing `ffi/pave_mobile/app` TLV commands (`LOAD_HTML`, `EVAL_JS`,
`HAPTIC`, `SHARE`, `NOTIFY`, `OPEN_URL`, `STATUS_BAR`, `SECURE_SET`, `BIOMETRIC_AUTH`).
- Given `len(pkg_id) <= 160`
- Returns `len(result) >= 512`
