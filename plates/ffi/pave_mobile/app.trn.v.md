# ffi/pave_mobile/app

Pure, Z3-verified (`Only: alloc`) Pave Mobile controller runtime and binary TLV command-buffer
protocol for Android (`WebView` + `PaveAndroid`) and iOS (`WKWebView` + `webkit.messageHandlers.pave`).

Every native host shell speaks the same deterministic little-endian TLV wire format:
- **Inbound event (Host -> Terrane):** `[u8 kind][u32_le payload_len][payload...]`
- **Outbound command batch (Terrane -> Host):** `[u32_le cmd_count]` followed by `cmd_count`
  entries of `[u8 tag][u32_le payload_len][payload...]`.
- **Stdio line framing (Phase 1 zero-NDK subprocess bridge):** RFC 4648 Base64 encoding of the
  exact binary TLV frames delimited by `\n`, allowing unmodified binary TLV reuse in Phase 2
  in-process JNI `.so` and iOS `libapp.a` shells.

## Constants
- `MOBILE_EVENT_NONE = 0`
- `MOBILE_EVENT_INIT = 1`
- `MOBILE_EVENT_ACTION = 2`
- `MOBILE_EVENT_RESUME = 3`
- `MOBILE_EVENT_PAUSE = 4`
- `MOBILE_EVENT_BACK = 5`
- `MOBILE_EVENT_THEME_DARK = 6`
- `MOBILE_EVENT_THEME_LIGHT = 7`
- `MOBILE_EVENT_DEEP_LINK = 8`
- `MOBILE_EVENT_BIOMETRIC_OK = 9`
- `MOBILE_EVENT_BIOMETRIC_FAIL = 10`
- `MOBILE_EVENT_PERM_DENIED = 11`
- `MOBILE_EVENT_ORIENTATION = 12`
- `MOBILE_EVENT_CONNECTIVITY = 13`
- `MOBILE_EVENT_SENSOR = 14`
- `MOBILE_EVENT_LOCATION = 15`
- `MOBILE_EVENT_MEDIA_RESULT = 16`
- `MOBILE_EVENT_SECURE_VALUE = 17`
- `CMD_LOAD_HTML = 1`
- `CMD_EVAL_JS = 2`
- `CMD_HAPTIC = 3`
- `CMD_SHARE = 4`
- `CMD_NOTIFY = 5`
- `CMD_OPEN_URL = 6`
- `CMD_STATUS_BAR = 7`
- `CMD_SECURE_SET = 8`
- `CMD_BIOMETRIC_AUTH = 9`
- `CMD_SECURE_GET = 10`
- `CMD_SECURE_DELETE = 11`
- `CMD_LOCK_ORIENTATION = 12`
- `CMD_KEEP_AWAKE = 13`
- `CMD_TORCH = 14`
- `CMD_CLIPBOARD_SET = 15`
- `CMD_SENSOR_START = 16`
- `CMD_SENSOR_STOP = 17`
- `CMD_LOCATION_ONCE = 18`
- `CMD_CAMERA_CAPTURE = 19`
- `CMD_PICK_PHOTO = 20`
- `HAPTIC_LIGHT = 1`
- `HAPTIC_MEDIUM = 2`
- `HAPTIC_HEAVY = 3`
- `HAPTIC_SUCCESS = 4`
- `HAPTIC_ERROR = 5`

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

## Invariants
- `MobileApp`: `0 <= cmd_count <= 256`

## Behavior

### `mobile_app_bridge_script() -> bytes`
Returns the inline JavaScript WebView bridge from `ext/pave/webview::webview_bridge_js` wiring
`pave-action` clicks and form submissions directly to `window.PaveAndroid.postMessage` (Android)
and `window.webkit.messageHandlers.pave.postMessage` (iOS).
- Returns `len(result) >= 256`

### `mobile_app_runtime_tags() -> bytes`
Returns the combined `<script>` tags (`ext/pave/webview::webview_runtime_tags`) bundling the
WebView `pave-action` / `__paveSwap` bridge and `ext/pave/components` Light-DOM Web Components
for single-tag `@raw(pave_runtime)` injection into compiled `views/*.html` templates.
- Returns `len(result) >= 512`

### `mobile_event_encode(kind: int, payload: bytes) -> bytes`
Encodes a host-to-Terrane `MobileEvent` into binary TLV `[u8 kind][u32_le len][payload...]`.
- Given `0 <= kind <= 255 and len(payload) <= 65535`
- Returns `len(result) == len(payload) + 5`

| kind | payload | returns |
| --- | --- | --- |
| 1 | "" | b"\x01\x00\x00\x00\x00" |
| 2 | "go" | b"\x02\x02\x00\x00\x00go" |

### `mobile_event_decode(raw: bytes) -> MobileEvent`
Decodes a binary TLV event frame `[u8 kind][u32_le len][payload...]`; malformed, truncated, or
out-of-range frames safely decode to `MOBILE_EVENT_NONE` with empty data.
- Given `len(raw) <= 65540`
- Unchecked: `constructs MobileEvent record from validated TLV frame`

### `mobile_event_kind(ev: MobileEvent) -> int`
Returns the numeric event kind (`MOBILE_EVENT_*`) of `ev`.
- Returns `0 <= result <= 255`
- Unchecked: `inspects MobileEvent kind field`

### `mobile_event_data(ev: MobileEvent) -> bytes`
Returns the raw payload bytes of `ev`.
- Unchecked: `inspects MobileEvent data field`

### `mobile_event_action_name(ev: MobileEvent) -> bytes`
Extracts the action name before `?` from a `MOBILE_EVENT_ACTION` payload via `ext/pave/webview`.
- Unchecked: `extracts action name from MobileEvent data`

### `mobile_event_action_payload(ev: MobileEvent) -> bytes`
Extracts the optional payload after `?` from a `MOBILE_EVENT_ACTION` payload via `ext/pave/webview`.
- Unchecked: `extracts action payload from MobileEvent data`

### `mobile_stdio_decode_line(line: bytes) -> MobileEvent`
Trims trailing CR/LF/whitespace from a stdin line, Base64-decodes it via `std/crypto/encoding`,
and decodes the inner binary TLV event frame.
- Given `len(line) <= 349528`
- Unchecked: `decodes Base64-framed TLV line into MobileEvent`

### `mobile_stdio_encode_line(batch: bytes) -> bytes`
Base64-encodes a binary TLV command batch and appends a single trailing newline (`0x0A`) for
stdout delivery to the mobile host shell.
- Given `len(batch) <= 262144`
- Returns `1 <= len(result) <= 349528`

| batch | returns |
| --- | --- |
| b"\x00\x00\x00\x00" | "AAAAAA==\n" |

### `mobile_app_new() -> MobileApp`
Creates a fresh `MobileApp` command accumulator initialized with `cmd_count = 0` and `is_dark = false`.
- Returns `result.cmd_count == 0 and result.is_dark == false`

### `mobile_app_is_dark(app: MobileApp) -> bool`
Returns `true` when the mobile host shell is currently in dark mode.
- Returns `result == app.is_dark`

### `mobile_app_set_dark(app: MobileApp, dark: bool) -> unit`
Updates the tracked mobile OS theme state on `app`.
- Returns `app.is_dark == dark`

### `mobile_app_pending_count(app: MobileApp) -> int`
Returns the number of queued TLV commands waiting to be flushed by `mobile_app_take_commands`.
- Returns `result == app.cmd_count and 0 <= result <= 256`

### `mobile_app_load_html(app: MobileApp, html: bytes) -> bool`
Queues a `CMD_LOAD_HTML` command to load a compiled full-page HTML document into the mobile WebView.
- Given `len(html) <= 65535`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_eval_js(app: MobileApp, js: bytes) -> bool`
Queues a `CMD_EVAL_JS` command to execute a JavaScript patch inside the live mobile WebView.
- Given `len(js) <= 65535`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_swap(app: MobileApp, target_id: bytes, fragment_html: bytes) -> bool`
Queues a `CMD_EVAL_JS` command running `ext/pave/webview::webview_swap_js` to swap a compiled
partial HTML fragment into `#<target_id>` while preserving `[pave-preserve]` elements.
- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on escaped webview_swap_js length <= 65535`

### `mobile_app_swap_outer(app: MobileApp, target_id: bytes, fragment_html: bytes) -> bool`
Queues a `CMD_EVAL_JS` command replacing `#<target_id>` (`outerHTML`) with a compiled partial fragment.
- Given `len(target_id) <= 128 and len(fragment_html) <= 32768`
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on escaped webview_swap_outer_js length <= 65535`

### `mobile_app_set_text(app: MobileApp, target_id: bytes, text: bytes) -> bool`
Queues a `CMD_EVAL_JS` command safely updating `textContent` of `#<target_id>`.
- Given `len(target_id) <= 128 and len(text) <= 4096`
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on escaped webview_set_text_js length <= 65535`

### `mobile_app_status_bar(app: MobileApp, dark: bool) -> bool`
Queues a `CMD_STATUS_BAR` command switching Android/iOS status-bar chrome (`1` dark, `0` light).
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_sync_theme(app: MobileApp) -> bool`
Atomically queues both `CMD_STATUS_BAR` and `CMD_EVAL_JS` (`webview_theme_js`) matching `app.is_dark`.
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 2) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on webview_theme_js length <= 65535`

### `mobile_app_haptic(app: MobileApp, style: int) -> bool`
Queues a `CMD_HAPTIC` feedback command when `HAPTIC_LIGHT <= style <= HAPTIC_ERROR`; rejects
invalid styles without mutating `app`.
- Returns `result == (old(app.cmd_count) < 256 and 1 <= style <= 5) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_share(app: MobileApp, title: bytes, text: bytes) -> bool`
Queues a `CMD_SHARE` native OS share-sheet command encoded as `title\x00text`.
- Given `len(title) <= 256 and len(text) <= 4096`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_notify(app: MobileApp, title: bytes, body: bytes) -> bool`
Queues a `CMD_NOTIFY` local mobile notification command encoded as `title\x00body`.
- Given `len(title) <= 256 and len(body) <= 2048`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_open_url(app: MobileApp, url: bytes) -> bool`
Validates `url` against `std/html/builder::html_safe_href` (rejecting `javascript:`, `data:`,
`file:`, and control characters) and queues a `CMD_OPEN_URL` command when safe.
- Given `len(url) <= 2048`
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on std/html/builder::html_safe_href allowlist check`

### `mobile_app_secure_set(app: MobileApp, key: bytes, value: bytes) -> bool`
Queues a `CMD_SECURE_SET` command (`key\x00value`) for Android Keystore / iOS Keychain storage;
rejects empty keys or keys containing NUL bytes.
- Given `len(key) <= 128 and len(value) <= 4096`
- Returns `(result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count)) and app.cmd_count <= 256`
- Unchecked: `depends on non-empty NUL-free key validation`

### `mobile_app_biometric_auth(app: MobileApp, reason: bytes) -> bool`
Queues a `CMD_BIOMETRIC_AUTH` prompt request (`BiometricPrompt` / `LAContext`) with UTF-8 `reason`.
- Given `len(reason) <= 256`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_push_raw_cmd(app: MobileApp, tag: int, payload: bytes) -> bool`
Low-level TLV command queue primitive used by sibling `ffi/pave_mobile/{device,sensors,media,storage}`
modules to enqueue a validated `[u8 tag][u32_le len][payload]` command onto `app`.
- Given `1 <= tag <= 255 and len(payload) <= 65535`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `mobile_app_take_commands(app: MobileApp) -> bytes`
Serializes all queued TLV commands into `[u32_le count][tlvs...]` and resets `app` to `cmd_count = 0`.
- Returns `app.cmd_count == 0 and 4 <= len(result) <= 262144`

### `mobile_cmd_count(batch: bytes) -> int`
Reads the `u32_le` command count from a TLV command batch (returning `0` on malformed/short input).
- Given `len(batch) <= 262144`
- Returns `result >= 0`

| batch | returns |
| --- | --- |
| "" | 0 |
| b"\x00\x00\x00\x00" | 0 |
| b"\x02\x00\x00\x00" | 2 |

### `mobile_cmd_tag_at(batch: bytes, idx: int) -> int`
Returns the command tag (`CMD_*`) at 0-based index `idx` inside a TLV command batch, or `0` when
`idx` is out of bounds or the batch is truncated.
- Given `len(batch) <= 262144 and 0 <= idx <= 256`
- Returns `0 <= result <= 255`

| batch | idx | returns |
| --- | --- | --- |
| b"\x01\x00\x00\x00\x03\x01\x00\x00\x00\x04" | 0 | 3 |
| b"\x01\x00\x00\x00\x03\x01\x00\x00\x00\x04" | 1 | 0 |

### `mobile_cmd_payload_at(batch: bytes, idx: int) -> bytes`
Returns the payload bytes of the command at 0-based index `idx` inside a TLV command batch, or
empty bytes when `idx` is out of bounds or the batch is truncated.
- Given `len(batch) <= 262144 and 0 <= idx <= 256`

| batch | idx | returns |
| --- | --- | --- |
| b"\x01\x00\x00\x00\x06\x02\x00\x00\x00ok" | 0 | "ok" |
| b"\x01\x00\x00\x00\x06\x02\x00\x00\x00ok" | 1 | "" |
