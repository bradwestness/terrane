# ffi/pave_mobile/tests/mobile_qol_suite

Pure `Only: alloc` unit tests for Pave Mobile 1.2.0 QoL batteries:
- `mobile_app_swap_{append,prepend,oob}`, `mobile_app_toast`, `mobile_app_set_insets_css`
- `mobile_app_notify_schedule`, `mobile_app_badge_set`, `mobile_app_pick_file`, `mobile_app_export_file`
- `MOBILE_EVENT_REFRESH` & `MOBILE_EVENT_INSETS` TLV roundtrips
- `ffi/pave_mobile/nav` bounded navigation stack (`push`, `pop`, `replace`, `reset`, `can_go_back`)
- `ffi/pave_mobile/testing` TLV + `ext/pave/dom` CSS selector assertions

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ffi/pave_mobile` (allow: `alloc`)

## Limits
- Overflow: checked

## Tests

### `test_mobile_nav_stack() -> bool`
Verifies `mobile_nav_new`, `mobile_nav_push`, `mobile_nav_pop`, `mobile_nav_replace`, `mobile_nav_reset`, `mobile_nav_current`, and root underflow protection.

### `test_mobile_qol_cmds_and_testing_harness() -> bool`
Verifies `mobile_app_toast`, `mobile_app_swap_{append,prepend,oob}`, `mobile_app_set_insets_css`, `CMD_NOTIFY_SCHEDULE`, `CMD_BADGE_SET`, `CMD_PICK_FILE`, `CMD_EXPORT_FILE`, and `ffi/pave_mobile/testing` CSS-selector & TLV assertions.
