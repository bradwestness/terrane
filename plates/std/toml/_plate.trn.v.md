# std/toml

Zero-dependency, Z3-verified TOML v1.0 configuration parser (`parser`) supporting `[table]` and
`[nested.table]` sections, bare/quoted/dotted keys, basic and literal strings, decimal/underscore/hex
integers, booleans, inline arrays, and `#` comments.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked
