# ffi/pave_desktop/tests/desktop_qol_suite

Pure `Only: alloc` unit test suite for Pave Desktop 1.2.0 QoL codecs:
- Dynamic custom D-Bus SNI/DBusMenu tray specs (`ffi/sni_wire::sni_menu_get_layout_custom`,
  `sni_menu_get_group_props_custom`, `sni_menu_action_for_id`)
- Window geometry JSON encode/decode & clamping (`ffi/pave_desktop/state::geometry_new`,
  `geometry_encode_json`, `geometry_decode_json`)
- Sanitized XDG `.desktop` and XML-escaped macOS `LaunchAgents` `.plist` autostart generators

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ffi/sni_wire` (allow: `alloc`)
- `ffi/pave_desktop` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_custom_tray_menu_wire() -> bool`
Verifies `sni_menu_get_layout_custom`, `sni_menu_get_group_props_custom`, and `sni_menu_action_for_id`.

### `test_geometry_json_and_autostart_manifests() -> bool`
Verifies `geometry_encode_json`/`geometry_decode_json` clamping and `autostart_desktop_entry`/`autostart_macos_plist` sanitization.
