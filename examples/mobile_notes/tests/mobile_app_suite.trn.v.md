# mobile_notes/tests/mobile_app_suite

Zero-device pure unit tests verifying `mobile_notes/core`, compiled `views/*.html` XSS
auto-escaping, and `mobile_notes/controller` TLV command generation (`LOAD_HTML`, `EVAL_JS`
partial swaps, `HAPTIC`, `SHARE`, `STATUS_BAR`, `SECURE_SET`, `OPEN_URL`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ffi/pave_mobile` (allow: `alloc`)
- `mobile_notes` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_mobile_notes_controller_flow() -> bool`
Drives `INIT`, `ACTION(add)` with an XSS payload, `ACTION(toggle)`, `ACTION(share)`,
`ACTION(delete)`, and `THEME_DARK` through `handle_mobile_event` and verifies every emitted TLV
command and auto-escaped HTML fragment without an Android device or emulator.
