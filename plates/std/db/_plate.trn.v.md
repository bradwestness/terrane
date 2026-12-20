# std/db

Capability-confined key-value database plate bundling virtualized `SimDb` (`store`, `Only: alloc, db`) and durable, crash-safe file-backed key-value storage (`file_store`, `Only: alloc, fs`) with prefix listing.

## Permissions
- Only: `alloc, db, fs`

## Limits
- Wasm size: <= 12 KB
- Memory: <= 256 KB
- Fuel: <= 100,000
- Overflow: checked
