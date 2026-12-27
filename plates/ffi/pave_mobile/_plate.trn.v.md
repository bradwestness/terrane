# ffi/pave_mobile

**Pave Mobile** — the paved path for zero-React-Native / zero-Flutter mobile applications in
Terrane on Android (and iOS). Builds directly on compile-time `views/*.html`, pure
`ext/pave/webview` (`pave-action`, `window.__paveSwap`, `window.__paveTheme`, Light-DOM `<pave-*>`
Web Components), and a Z3-verified binary TLV command-buffer protocol shared across thin native
`WebView` / `WKWebView` host shells:

- `ffi/pave_mobile/app` — pure (`Only: alloc`) mobile controller runtime (`MobileEvent`,
  `MobileApp`, TLV event/command codecs, Base64 line-delimited stdio framing, view-swap helpers,
  haptics, native share sheet, local notifications, allowlist-validated external URL launch,
  status-bar theme sync, secure keystore writes, and biometric auth requests).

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
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Overflow: checked
