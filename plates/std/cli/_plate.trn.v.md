# std/cli

Ergonomic, zero-dependency CLI argument parsing (`args`) for standalone Terrane command-line
applications, operating on NUL-delimited `argv` byte buffers (`arg1\0arg2\0...`) passed to
`main(args: bytes)`.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 500,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 600
- Overflow: checked
