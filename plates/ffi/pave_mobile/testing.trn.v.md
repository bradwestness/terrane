# ffi/pave_mobile/testing

Pure, zero-device (`Only: alloc`) Pave Mobile controller test harness combining TLV command-batch
inspection (`ffi/pave_mobile/app`) with CSS-selector HTML assertions (`ext/pave/dom`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/pave` (allow: `alloc`)
- `ffi/pave_mobile/app` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `mobile_assert_cmd_count(batch: bytes, expected: int) -> bool`
Returns `true` iff `batch` contains exactly `expected` TLV commands.
- Given `len(batch) <= 262144`
- Unchecked: `compares mobile_cmd_count(batch) == expected`

### `mobile_assert_has_cmd(batch: bytes, tag: int) -> bool`
Returns `true` iff any command in `batch` has tag `tag`.
- Given `len(batch) <= 262144 and 1 <= tag <= 255`
- Unchecked: `scans TLV command tags in batch`

### `mobile_assert_haptic(batch: bytes, style: int) -> bool`
Returns `true` iff `batch` contains a `CMD_HAPTIC` command with haptic style `style`.
- Given `len(batch) <= 262144 and 1 <= style <= 5`
- Unchecked: `scans CMD_HAPTIC payloads in batch`

### `mobile_batch_last_html(batch: bytes) -> bytes`
Extracts the payload of the last `CMD_LOAD_HTML` command in `batch` (or `""` if none).
- Given `len(batch) <= 262144`
- Unchecked: `extracts latest CMD_LOAD_HTML document from batch`

### `mobile_assert_select_count(batch: bytes, selector: bytes, expected: int) -> bool`
Returns `true` iff the latest `CMD_LOAD_HTML` document in `batch` has exactly `expected` elements
matching CSS `selector` via `ext/pave/dom::html_select_count`.
- Given `len(batch) <= 262144`
- Unchecked: `runs CSS selector count over latest CMD_LOAD_HTML document`

### `mobile_assert_select_text(batch: bytes, selector: bytes, expected: bytes) -> bool`
Returns `true` iff the first element matching CSS `selector` in the latest `CMD_LOAD_HTML`
document has inner text equal to `expected`.
- Given `len(batch) <= 262144`
- Unchecked: `runs CSS selector text match over latest CMD_LOAD_HTML document`

### `mobile_assert_eval_contains(batch: bytes, needle: bytes) -> bool`
Returns `true` iff any `CMD_EVAL_JS` command payload in `batch` contains `needle` (useful for
verifying `mobile_app_swap`, `mobile_app_toast`, and `mobile_app_set_insets_css`).
- Given `len(batch) <= 262144`
- Unchecked: `scans CMD_EVAL_JS payloads for substring needle`
