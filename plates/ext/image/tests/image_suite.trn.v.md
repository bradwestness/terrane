# ext/image/tests/image_suite

Unit tests for `ext/image/{core,png,jpeg,webp}` verifying PNG/JPEG/WebP/GIF header dimension
probing, RGBA8 PNG decoding (direct RGBA and indexed `PLTE` + `tRNS`), baseline JPEG decoding,
area-averaging proportional resizing, lossy RFC 6386 VP8 WebP encoding, lossless VP8L RGBA + LZ77
RLE WebP encoding, and unified `image_decode` / `webp_encode` auto-dispatch.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/image` (allow: `alloc`)

## Limits
- Wasm size: <= 128 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Overflow: checked

## Tests

### `test_png_decode_and_dims() -> bool`

Verifies PNG header dimension probing, direct RGBA8 PNG decoding, indexed `PLTE` + `tRNS` PNG
decoding, alpha detection, and rejection of truncated/invalid payloads.

### `test_jpeg_decode_and_resize() -> bool`

Verifies JPEG header dimension probing, baseline `SOF0` JPEG decoding, color accuracy, and
proportional area-averaging resizing (`image_resize_fit_width`).

### `test_webp_vp8_and_vp8l_encode() -> bool`

Verifies lossy VP8 (`RIFF....WEBPVP8 `) encoding for opaque images, lossless VP8L
(`RIFF....WEBPVP8L`) encoding with LZ77 RLE compression for transparent images, `image_dims`
round-trip on generated WebP buffers, and unified `webp_encode` / `image_decode` dispatch.
