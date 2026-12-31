# ext/pave/uploads

Hardened file upload validation, magic-byte content sniffing, content-addressed BLAKE3 storage,
and pure-Terrane WebP image transcoding (`Only: alloc, fs`). Never trusts client-supplied
`Content-Type` headers or filenames.

## Constants
- `UPLOAD_KIND_UNKNOWN = 0`
- `UPLOAD_KIND_PNG = 1`
- `UPLOAD_KIND_JPEG = 2`
- `UPLOAD_KIND_WEBP = 3`
- `UPLOAD_KIND_GIF = 4`
- `UPLOAD_KIND_PDF = 5`
- `UPLOAD_KIND_TEXT = 6`
- `UPLOAD_ALLOW_IMAGES = 30`
- `UPLOAD_ALLOW_ALL_SAFE = 126`

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `ext/image` (allow: `alloc`)

## Limits
- Wasm size: <= 144 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Behavior

### `upload_sniff_kind(data: bytes) -> int`

Inspects magic bytes of `data` (ignoring any client `Content-Type` header) and returns one of
`UPLOAD_KIND_PNG` (`1`), `UPLOAD_KIND_JPEG` (`2`), `UPLOAD_KIND_WEBP` (`3`), `UPLOAD_KIND_GIF`
(`4`), `UPLOAD_KIND_PDF` (`5`), `UPLOAD_KIND_TEXT` (`6`), or `UPLOAD_KIND_UNKNOWN` (`0`).

- Returns `result >= 0 and result <= 6`

| data | returns |
| --- | --- |
| "" | 0 |
| b"\x89PNG\r\n\x1a\nxxxx" | 1 |
| b"\xff\xd8\xff\xe0" | 2 |
| b"RIFF\x10\x00\x00\x00WEBP" | 3 |
| "GIF89a1234" | 4 |
| "%PDF-1.7\n" | 5 |
| "hello world\n" | 6 |

### `upload_kind_ext(kind: int) -> bytes`

Returns the canonical lowercase file extension (including leading `.`) for `kind`, or `""` for
unknown kinds.

| kind | returns |
| --- | --- |
| 1 | ".png" |
| 2 | ".jpg" |
| 3 | ".webp" |
| 4 | ".gif" |
| 5 | ".pdf" |
| 6 | ".txt" |
| 0 | "" |

### `upload_kind_mime(kind: int) -> bytes`

Returns the canonical MIME type for `kind` (defaulting to `"application/octet-stream"`).

| kind | returns |
| --- | --- |
| 1 | "image/png" |
| 2 | "image/jpeg" |
| 3 | "image/webp" |
| 5 | "application/pdf" |
| 0 | "application/octet-stream" |

### `upload_validate(data: bytes, max_bytes: int, allow_mask: int) -> UploadCheck`

Validates `data` against non-empty, `len(data) <= max_bytes`, magic-byte sniffing, and
`allow_mask` bitmask (`(1 << kind)`).

- Given `max_bytes >= 1 and max_bytes <= 67108864`
- Returns `result.kind >= 0 and result.kind <= 6`

### `upload_content_name(data: bytes, kind: int) -> bytes`

Computes a deterministic, path-traversal-free filename `<32-hex-blake3><ext>` from `data` and
canonical `kind` (or `""` if `kind` is invalid).

- Returns `(kind >= 1 and kind <= 6 implies len(result) >= 35) and ((kind < 1 or kind > 6) implies len(result) == 0)`

### `upload_save_file(dest_dir: bytes, data: bytes, max_bytes: int, allow_mask: int) -> UploadSaved`

Validates `data` (magic bytes + size cap + allow mask), computes its content-addressed BLAKE3
filename, and atomically writes `dest_dir/<hash><ext>` via `std/fs/file::write_atomic`.

- Given `len(dest_dir) >= 1 and len(dest_dir) <= 1024 and max_bytes >= 1 and max_bytes <= 67108864`
- Unchecked: `writes validated upload atomically to filesystem`

### `upload_save_image_webp(dest_dir: bytes, data: bytes, max_bytes: int, max_width: int, quality: int) -> UploadSaved`

Sniffs an uploaded PNG/JPEG/WebP image, decodes it in pure Terrane via `ext/image/webp`, resizes
proportionally when wider than `max_width`, re-encodes to stripped clean WebP (`quality` clamped to
`1..=100`), and atomically saves `dest_dir/<hash>.webp`.

- Given `len(dest_dir) >= 1 and len(dest_dir) <= 1024 and max_bytes >= 1 and max_bytes <= 16777216 and max_width >= 16 and max_width <= 8192`
- Unchecked: `decodes, resizes, encodes WebP, and writes atomically to filesystem`
