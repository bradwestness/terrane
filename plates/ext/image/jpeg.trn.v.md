# ext/image/jpeg

Pure-Terrane, Z3-verified Baseline (`SOF0`/`SOF1`) and Progressive (`SOF2`) JPEG decoder
(`jpeg_decode`) supporting 8-bit and 16-bit quantization tables (`DQT`), canonical Huffman tables
(`DHT`), restart intervals (`DRI`/`RST0..7`), grayscale and 3-component YCbCr (4:4:4, 4:2:2,
4:2:0, 4:4:0), multi-scan progressive spectral selection and successive approximation, integer
8x8 IDCT, and automatic 2x2 decimation for > 16 MP photos.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `ext/image/core` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `jpeg_decode(data: bytes) -> ext/image/core::Image`

Decodes a Baseline (`SOF0`/`SOF1`) or Progressive (`SOF2`) JPEG buffer into a canonical RGBA8
`ext/image/core::Image`, returning `image_invalid()` (`ok == false`) on malformed headers,
unsupported arithmetic/lossless modes, or truncated scans.

- Returns `(not result.ok) or (result.width >= 1 and result.height >= 1 and len(result.rgba) == result.width * result.height * 4)`
