# ext/brotli

Opt-in pure-Terrane, Z3-verified RFC 7932 Brotli (`Content-Encoding: br`) codec and mandatory
122,784-byte Appendix A static dictionary + 121 Appendix B transforms.

Kept as a separate opt-in plate (outside `std/compress` and `std/http/encoding`) so binaries
and Wasm modules that do not explicitly import `ext/brotli` pay zero bytes for the static
dictionary.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 200 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked
