# ext/image/core

Canonical RGBA8 `Image` representation, pure-Terrane header dimension probing (PNG, JPEG, WebP,
GIF), alpha detection, and anti-aliased area-averaging / bilinear downscaling.

## Constants
- `MAX_IMAGE_DIM = 8192`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `image_invalid() -> Image`

Returns an empty failed `Image` (`ok == false`, `width == 0`, `height == 0`).

- Returns `not result.ok and result.width == 0 and result.height == 0`

### `image_new(width: int, height: int, rgba: bytes) -> Image`

Constructs a validated RGBA8 `Image` when `1 <= width <= 8192`, `1 <= height <= 8192`, and
`len(rgba) == width * height * 4`, or returns `image_invalid()` otherwise.

- Returns `(not result.ok) or (result.width >= 1 and result.height >= 1 and len(result.rgba) == result.width * result.height * 4)`

### `image_dims(data: bytes) -> int`

Probes PNG (`IHDR`), JPEG (`SOF0`–`SOF3`), WebP (`VP8 `/`VP8L`/`VP8X`), or GIF (`GIF87a`/`GIF89a`)
headers without decoding pixels, returning `(width << 32) | height` or `0` if unrecognized/truncated.

- Returns `result >= 0`

| data | returns |
| --- | --- |
| "" | 0 |
| "not an image" | 0 |
| b"GIF89a\x02\x00\x03\x00" | 8589934595 |

### `image_dims_w(packed: int) -> int`

Extracts the width from a packed `image_dims` value (`packed >> 32`).

- Given `packed >= 0`
- Returns `result >= 0`

| packed | returns |
| --- | --- |
| 0 | 0 |
| 4294967297 | 1 |

### `image_dims_h(packed: int) -> int`

Extracts the height from a packed `image_dims` value (`packed & 0xFFFFFFFF`).

- Given `packed >= 0`
- Returns `result >= 0`

| packed | returns |
| --- | --- |
| 0 | 0 |
| 4294967297 | 1 |

### `image_has_alpha(img: Image) -> bool`

Returns `true` if `img.ok` and any pixel has alpha `< 255`.

- Returns `(not img.ok) implies (not result)`
- Returns `(img.ok and len(img.rgba) >= 4 and load_u8(img.rgba, 3) < 255) implies result`

### `image_resize_fit_width(img: Image, target_w: int) -> Image`

Resizes `img` proportionally to `target_w` pixels wide using exact box-area averaging (when
downscaling) or bilinear interpolation (when upscaling). If `target_w >= img.width`, returns `img`
unchanged.

- Given `target_w >= 1 and target_w <= 8192`
- Returns `(not result.ok) or (result.width >= 1 and result.height >= 1)`
