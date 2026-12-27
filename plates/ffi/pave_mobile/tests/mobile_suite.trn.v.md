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

### `test_device_sensors_media_and_permissions() -> bool`
Verifies `ffi/pave_mobile/{device,sensors,media}` commands and codecs: orientation lock, keep-awake,
torch, clipboard, sensor 50 ms cadence floor clamping, fixed-point `SensorSample` & `LocationFix`
round-trips, `media_camera_capture` / `media_pick_photo`, path-traversal sanitization in
`media_local_url`, `secure_get` / `secure_value`, and `MOBILE_EVENT_PERM_DENIED` decoding.
