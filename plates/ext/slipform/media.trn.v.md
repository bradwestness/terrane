# ext/slipform/media

Reusable pure-Terrane responsive WebP image pipeline (`Only: alloc, fs`) backed by `ext/image`
(`png`/`jpeg` decode, anti-aliased area-averaging downscale, lossless VP8L / lossy VP8 WebP
encode) and `std/crypto/mac` SHA-256 content hashing. Generates cached `480w`/`960w`/`1600w` `.webp`
variants on disk and emits semantic `<picture>` / `srcset` HTML with exact intrinsic `width` and
`height` attributes to prevent layout shift (CLS).

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)
- `std/text` (allow: `alloc`)
- `ext/image` (allow: `alloc`)
- `ext/slipform/blog` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `media_build_responsive_webp` during your Slipform site build to emit content-hashed responsive WebP variants (`480w`, `960w`, `1600w`) with automatic disk cache skipping when the source hash already exists.

## Behavior

### `media_picture_html(srcset: bytes, fallback_src: bytes, alt: bytes, sizes_attr: bytes, width: int, height: int) -> bytes`

Renders a semantic, HTML-escaped `<picture><source type="image/webp" srcset="..." sizes="..."><img src="..." alt="..." width="..." height="..." loading="lazy" decoding="async"></picture>`
element (omitting `width`/`height` attributes if `<= 0` and defaulting `sizes` to
`"(max-width: 760px) 100vw, 760px"` when empty).

- Returns `len(result) >= 24`

### `media_build_responsive_webp(src_path: bytes, out_dir: bytes, url_prefix: bytes, alt: bytes, sizes_attr: bytes, quality: int) -> bytes`

Reads a PNG or JPEG image at `src_path`, decodes it via `ext/image/webp::image_decode`, computes
an 8-hex BLAKE3 content fingerprint of the source bytes, emits responsive `.webp` variants
(`480w`, `960w`, `1600w`, capped at intrinsic width) into `out_dir` (skipping re-encoding when the
fingerprinted file already exists), and returns the `<picture>` HTML referencing `<url_prefix>/...`
with exact intrinsic `width` and `height`. Returns `""` if `src_path` cannot be read or decoded.

- Returns `len(result) >= 0`
- Unchecked: `reads and writes fingerprinted WebP image files via fs effect`
