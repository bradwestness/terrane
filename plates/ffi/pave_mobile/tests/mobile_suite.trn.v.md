# ffi/pave_mobile/tests/mobile_suite

Zero-device pure unit tests verifying `ffi/pave_mobile/app` TLV event/command codecs, Base64
stdio framing, safe URL allowlist enforcement, `ext/pave/webview` partial swap composition, and
command batch reset semantics.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ffi/pave_mobile` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_event_and_stdio_roundtrip() -> bool`
Verifies binary TLV event encoding/decoding, `action?payload` extraction, Base64 line framing
(including CRLF stripping), and malformed-frame rejection.

### `test_command_batch_and_safety_guards() -> bool`
Verifies `MobileApp` command queueing (`load_html`, `swap`, `sync_theme`, `haptic`, `share`,
`notify`, `open_url`, `secure_set`, `biometric_auth`), rejection of `javascript:` URLs, invalid
haptic styles, and empty/NUL keystore keys, plus `mobile_app_take_commands` reset behavior.
