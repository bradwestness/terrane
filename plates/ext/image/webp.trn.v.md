# ext/image/webp

Pure-Terrane, Z3-verified WebP encoder and unified image decoder (`Only: alloc`, zero FFI, zero
external tools):
- `webp_encode_vp8` — RFC 6386 lossy VP8 keyframe WebP encoder (YUV420, 16x16/8x8 intra prediction,
  4x4 DCT + Walsh-Hadamard, quality quantization, decoder-matched reconstruction, boolean range coder)
- `webp_encode_vp8l` — lossless VP8L WebP encoder (Subtract-Green transform, LZ77 back-references,
  canonical prefix coding, full RGBA alpha channel)
- `webp_encode` — automatically selects VP8L for images with alpha transparency (`alpha < 255`) and
  VP8 lossy for opaque images
- `image_decode` — auto-detects PNG and JPEG buffers and decodes to canonical RGBA8 `Image`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/image/core` (allow: `alloc`)
- `ext/image/png` (allow: `alloc`)
- `ext/image/jpeg` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `image_decode(data: bytes) -> ext/image/core::Image`

Auto-detects PNG (`\x89PNG`) or JPEG (`\xFF\xD8`) and decodes `data` into a canonical RGBA8
`ext/image/core::Image`, returning `image_invalid()` for unrecognized or corrupt inputs.

- Returns `(not result.ok) or (result.width >= 1 and result.height >= 1 and len(result.rgba) == result.width * result.height * 4)`

### `webp_encode_vp8(img: ext/image/core::Image, quality: int) -> bytes`

Encodes `img` into a standards-compliant RFC 6386 lossy VP8 WebP file (`RIFF....WEBPVP8 `) at
`quality` (`1..=100`), returning empty bytes if `not img.ok`.

- Given `quality >= 1 and quality <= 100`
- Returns `(not img.ok) implies len(result) == 0`
- Returns `(img.ok and img.width >= 1 and img.width <= 4096 and img.height >= 1 and img.height <= 4096 and len(img.rgba) == img.width * img.height * 4) implies len(result) >= 20`

### `webp_encode_vp8l(img: ext/image/core::Image) -> bytes`

Encodes `img` (including full RGBA alpha channel) into a standards-compliant lossless VP8L WebP
file (`RIFF....WEBPVP8L`), returning empty bytes if `not img.ok`.

- Returns `(not img.ok) implies len(result) == 0`
- Returns `(img.ok and img.width >= 1 and img.width <= 4096 and img.height >= 1 and img.height <= 4096 and len(img.rgba) == img.width * img.height * 4) implies len(result) >= 20`

### `webp_encode(img: ext/image/core::Image, quality: int) -> bytes`

Encodes `img` to WebP, selecting lossless VP8L when `image_has_alpha(img)` is true and lossy VP8
at `quality` (`1..=100`) when opaque.

- Given `quality >= 1 and quality <= 100`
- Returns `(not img.ok) implies len(result) == 0`
- Returns `(img.ok and img.width >= 1 and img.width <= 4096 and img.height >= 1 and img.height <= 4096 and len(img.rgba) == img.width * img.height * 4) implies len(result) >= 20`
