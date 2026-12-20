# std/compress

Pure-Terrane, Z3-verified compression codecs and checksums (`crc32`, `deflate`, `gzip`, `zstd_fse`,
`zstd`, `zstd_enc`) with strict decompression-bomb bounds and zero external C dependencies.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
