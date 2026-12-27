# mobile_notes

**Pave Mobile Notes** — reference zero-React-Native / zero-Flutter Pave Mobile application for
Android (`terrane bundle examples/mobile_notes --target android-arm64`).

Demonstrates the full Pave Mobile stack:
- Compile-time verified `views/index.html`, `views/partials/notes_list.html`, and
  `views/partials/note_item.html` with mobile safe-area insets (`viewport-fit=cover`,
  `env(safe-area-inset-*)`), Lucide SVG icons, `<form pave-action="add">`, and Light-DOM
  `<pave-copy>`.
- Pure, Z3-verified domain state (`mobile_notes/core`, `Only: alloc`) and pure controller
  (`mobile_notes/controller`, `Only: alloc`) driving `ffi/pave_mobile/app` TLV commands
  (`LOAD_HTML`, `EVAL_JS` partial swaps, `HAPTIC`, `SHARE`, `STATUS_BAR`, `SECURE_SET`,
  `OPEN_URL`).
- Zero-device controller + view + TLV unit tests (`tests/mobile_app_suite.trn.v.md`) and a thin
  `--mobile-stdio` Base64-TLV loop (`mobile_notes/main`) invoked by Android `MainActivity.kt`.

## App
- Id: `cc.westness.mobile-notes`
- Name: `Pave Mobile Notes`
- Mode: `window`
- Theme: `system`
- Device: `haptics, camera, sensors, location`

## Permissions
- Only: `alloc, io, fs`

## Entrypoint
- `mobile_notes/main::main`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cli` (allow: `alloc`)
- `ext/pave` (allow: `alloc, io, fs`)
- `ext/sqlite` (allow: `alloc, io, fs`)
- `ffi/pave_mobile` (allow: `alloc`)

## Limits
- Wasm size: <= 512 KB
- Memory: <= 8 MB
- Fuel: <= 5,000,000
- Overflow: checked
