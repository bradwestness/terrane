# ffi/pave_mobile

**Pave Mobile** — the paved path for zero-React-Native / zero-Flutter mobile applications in
Terrane on Android (and iOS). Builds directly on compile-time `views/*.html`, pure
`ext/pave/webview` (`pave-action`, `window.__paveSwap`, `window.__paveTheme`, Light-DOM `<pave-*>`
Web Components), and a Z3-verified binary TLV command-buffer protocol shared across thin native
`WebView` / `WKWebView` host shells:

- `ffi/pave_mobile/app` — pure (`Only: alloc`) mobile controller runtime (`MobileEvent`,
  `MobileApp`, TLV event/command codecs, Base64 line-delimited stdio framing, view-swap helpers,
  haptics, native share sheet, local notifications, allowlist-validated external URL launch,
  status-bar theme sync, secure keystore read/write/delete, permission-denied event decoding, and
  biometric auth requests).
- `ffi/pave_mobile/device` — orientation lock & rotation events, keep-screen-awake, torch,
  clipboard write, and connectivity state events.
- `ffi/pave_mobile/sensors` — lifecycle-managed throttled accelerometer/gyro/magnetometer/orientation
  subscriptions (`interval_ms >= 50` floor, auto-paused on background) and fixed-point microdegree
  GPS location fixes.
- `ffi/pave_mobile/media` — correlated camera capture & gallery photo picker requests plus
  sanitized `https://pave.local/media/<id>` zero-Base64 WebView media URLs.
- `ffi/pave_mobile/storage` — correlated secure storage read/delete (`secure_get`, `secure_delete`,
  `MOBILE_EVENT_SECURE_VALUE`) and typed `MOBILE_EVENT_PERM_DENIED` decoders.
- `ffi/pave_mobile/nav` — pure bounded navigation stack (`mobile_nav_new`, `mobile_nav_push`,
  `mobile_nav_pop`, `mobile_nav_replace`, `mobile_nav_reset`, `mobile_nav_current`,
  `mobile_nav_can_go_back`, `mobile_nav_depth`) for Android Back / iOS edge-swipe routing.
- `ffi/pave_mobile/testing` — zero-device mobile controller test harness combining TLV command
  batch assertions with `ext/pave/dom` CSS selectors (`mobile_assert_cmd_count`,
  `mobile_assert_has_cmd`, `mobile_assert_haptic`, `mobile_assert_select_count`,
  `mobile_assert_select_text`, `mobile_assert_eval_contains`).

Lives under `plates/ffi/` alongside `plates/ffi/pave_desktop/` so platform shell bindings remain
quarantined while keeping `ffi/pave_mobile/app` itself 100% pure, Z3-verifiable, and testable with
zero Android/iOS device or emulator required.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `std/html` (allow: `alloc`)
- `ext/pave` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Overflow: checked
