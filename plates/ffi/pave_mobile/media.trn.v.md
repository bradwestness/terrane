# ffi/pave_mobile/media

Pure (`Only: alloc`) Pave Mobile camera capture and photo picker commands plus zero-Base64
`https://pave.local/media/<id>` URL builders.

Captured images are stored by the native Android/iOS host shell in app-private cache storage
under an opaque alphanumeric `media_id` and streamed directly to the WebView via
`WebViewClient.shouldInterceptRequest` / `WKURLSchemeHandler` — avoiding multi-megabyte Base64
`evaluateJavascript` transfers while keeping `media_id` strictly sanitized against path traversal.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 1,500,000
- Overflow: checked

## Invariants
- `MediaResult`: `len(media_id) <= 64 and len(mime) <= 64`

## Behavior

### `media_camera_capture(app: ffi/pave_mobile/app::MobileApp, req_id: int, quality_pct: int, max_px: int) -> bool`
Queues a correlated `CMD_CAMERA_CAPTURE` (`[u32_le req_id][u8 clamped_quality][u16_le clamped_max_px]`)
clamping `quality_pct` to `10..=100` and `max_px` to `128..=4096`.
- Given `0 <= req_id <= 2147483647`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `media_pick_photo(app: ffi/pave_mobile/app::MobileApp, req_id: int, max_px: int) -> bool`
Queues a correlated `CMD_PICK_PHOTO` (`[u32_le req_id][u16_le clamped_max_px]`) launching the OS
photo picker (zero `CAMERA` permission required).
- Given `0 <= req_id <= 2147483647`
- Returns `result == (old(app.cmd_count) < 256) and (result implies app.cmd_count == old(app.cmd_count) + 1) and (not result implies app.cmd_count == old(app.cmd_count))`

### `media_sanitize_id(raw: bytes) -> bytes`
Sanitizes a media identifier to `[A-Za-z0-9_-]` (max 64 bytes), stripping slashes, dots, and
control characters to prevent path traversal or URL injection.
- Given `len(raw) <= 256`
- Returns `len(result) <= 64`

| raw | returns |
| --- | --- |
| "snap_42-ab" | "snap_42-ab" |
| "../../etc/passwd" | "etcpasswd" |
| "" | "" |

### `media_local_url(media_id: bytes) -> bytes`
Builds the safe WebView media URL `"https://pave.local/media/<sanitized_id>"`, or empty bytes
when `media_sanitize_id(media_id)` is empty.
- Given `len(media_id) <= 256`
- Returns `len(result) <= 96`

| media_id | returns |
| --- | --- |
| "snap_01" | "https://pave.local/media/snap_01" |
| "../bad" | "https://pave.local/media/bad" |
| ".." | "" |

### `media_encode_result(req_id: int, ok: bool, width: int, height: int, byte_len: int, media_id: bytes, mime: bytes) -> bytes`
Encodes a `MOBILE_EVENT_MEDIA_RESULT` payload (`[u32_le req_id][u8 ok][u32_le w][u32_le h][u32_le byte_len][media_id\x00mime]`).
- Given `0 <= req_id <= 2147483647 and 0 <= width <= 16384 and 0 <= height <= 16384 and 0 <= byte_len <= 104857600 and len(media_id) <= 64 and len(mime) <= 64`
- Returns `len(result) == len(media_id) + len(mime) + 18`

### `media_decode_event(ev: ffi/pave_mobile/app::MobileEvent) -> MediaResult`
Decodes a `MOBILE_EVENT_MEDIA_RESULT` event into a typed `MediaResult` (with `media_id`
automatically sanitized).
- Unchecked: `decodes MediaResult record from MobileEvent payload`
