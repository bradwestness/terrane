# ffi/pave_mobile/storage

Pure (`Only: alloc`) Pave Mobile secure storage (`CMD_SECURE_GET`, `CMD_SECURE_DELETE`,
`MOBILE_EVENT_SECURE_VALUE`) and runtime permission-denied (`MOBILE_EVENT_PERM_DENIED`)
TLV commands and decoders.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `secure_get(app: ffi/pave_mobile/app::MobileApp, req_id: int, key: bytes) -> bool`
Queues a correlated `CMD_SECURE_GET` command (`[u32_le req_id][key]`) to read a secret from
Android Keystore / iOS Keychain; rejects empty keys or keys containing NUL bytes.
- Given `0 <= req_id <= 2147483647 and len(key) <= 128`
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on non-empty NUL-free key validation`

### `secure_delete(app: ffi/pave_mobile/app::MobileApp, key: bytes) -> bool`
Queues a `CMD_SECURE_DELETE` command to remove `key` from Android Keystore / iOS Keychain;
rejects empty keys or keys containing NUL bytes.
- Given `len(key) <= 128`
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on non-empty NUL-free key validation`

### `perm_denied_encode(req_id: int, perm_name: bytes) -> bytes`
Encodes a `MOBILE_EVENT_PERM_DENIED` payload (`[u32_le req_id][perm_name]`).
- Given `0 <= req_id <= 2147483647 and len(perm_name) <= 64`
- Returns `len(result) == len(perm_name) + 4`

### `perm_denied_req_id(ev: ffi/pave_mobile/app::MobileEvent) -> int`
Extracts the correlated `req_id` from a `MOBILE_EVENT_PERM_DENIED` event (or `-1` if malformed).
- Returns `result >= -1`
- Unchecked: `decodes u32_le req_id from MobileEvent payload`

### `perm_denied_name(ev: ffi/pave_mobile/app::MobileEvent) -> bytes`
Extracts the denied permission slug (e.g. `"camera"`, `"location"`) from a
`MOBILE_EVENT_PERM_DENIED` event.
- Returns `len(result) <= 64`
- Unchecked: `slices permission name from MobileEvent payload`

### `secure_value_encode(req_id: int, found: bool, key: bytes, value: bytes) -> bytes`
Encodes a `MOBILE_EVENT_SECURE_VALUE` payload (`[u32_le req_id][u8 found][key\x00value]`).
- Given `0 <= req_id <= 2147483647 and len(key) <= 128 and len(value) <= 4096`
- Returns `len(result) == len(key) + len(value) + 6`

### `secure_value_req_id(ev: ffi/pave_mobile/app::MobileEvent) -> int`
Extracts `req_id` from a `MOBILE_EVENT_SECURE_VALUE` event (or `-1` if malformed).
- Returns `result >= -1`
- Unchecked: `decodes u32_le req_id from MobileEvent payload`

### `secure_value_found(ev: ffi/pave_mobile/app::MobileEvent) -> bool`
Returns `true` iff `ev` is a `MOBILE_EVENT_SECURE_VALUE` event with `found == 1`.
- Unchecked: `inspects found flag in MobileEvent payload`

### `secure_value_data(ev: ffi/pave_mobile/app::MobileEvent) -> bytes`
Extracts the secret value bytes after `key\x00` from a `MOBILE_EVENT_SECURE_VALUE` event.
- Unchecked: `slices value after NUL delimiter from MobileEvent payload`
