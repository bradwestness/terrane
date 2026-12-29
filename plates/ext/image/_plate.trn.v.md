# ext/image

Pure-Terrane, Z3-verified (`Only: alloc`, zero FFI, zero `unsafe`) image decoding, resizing, and
WebP encoding library for static site generators (**Slipform**), web servers (**Pave**), and
CLI tooling.

Modules:
- `ext/image/core` — canonical RGBA8 `Image`, fast header dimension probing (PNG, JPEG, WebP, GIF),
  alpha detection, and high-quality area-averaging / bilinear resizing (`image_resize_fit_width`).
- `ext/image/png` — RFC 2083 PNG decoder (`png_decode`) backed by `std/compress/deflate::zlib_decompress`
  supporting color types 0/2/3/4/6, `PLTE`/`tRNS`, bit depths 1/2/4/8/16, and all 5 scanline filters.
- `ext/image/jpeg` — Baseline (`SOF0`) and Progressive (`SOF2`) JPEG decoder (`jpeg_decode`) with
  Huffman (`DHT`), quantization (`DQT`), restart markers (`DRI`/`RST`), multi-scan spectral/refinement
  decoding, chroma upsampling, and integer 8x8 IDCT.
- `ext/image/webp` — RFC 6386 lossy VP8 WebP encoder (`webp_encode_vp8`), lossless VP8L WebP encoder
  (`webp_encode_vp8l`) for RGBA transparency, and auto-selecting `webp_encode` + `image_decode`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
