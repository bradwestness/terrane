# ext/image/png

Pure-Terrane, Z3-verified RFC 2083 PNG decoder (`png_decode`) backed by
`std/compress/deflate::zlib_decompress`, supporting color types 0 (Grayscale), 2 (RGB), 3 (Indexed
`PLTE` + `tRNS`), 4 (Grayscale + Alpha), and 6 (RGBA), bit depths 1/2/4/8/16, and all 5 PNG
scanline filter predictors (None, Sub, Up, Average, Paeth).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)
- `ext/image/core` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `png_decode(data: bytes) -> ext/image/core::Image`

Decodes a non-interlaced PNG image buffer into a canonical RGBA8 `Image`, returning
`image_invalid()` (`ok == false`) on malformed signatures, unsupported interlacing, corrupt zlib
streams, or truncated scanlines.

- Returns `(not result.ok) or (result.width >= 1 and result.height >= 1 and len(result.rgba) == result.width * result.height * 4)`
