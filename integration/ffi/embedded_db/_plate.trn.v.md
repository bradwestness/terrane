# integration/ffi/embedded_db

## Permissions
- Only: `alloc, clock, fs, io, ffi`

## Dependencies
- `std` (allow: `alloc, clock, fs, io`)
- `ffi` (allow: `alloc, ffi`)

## Limits
- Wasm size: <= 512 KB
- Max fn params: <= 10
- Max fn branches: <= 50
- Max file lines: <= 500
- Overflow: checked
