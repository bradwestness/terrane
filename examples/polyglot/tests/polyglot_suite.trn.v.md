# polyglot/tests/polyglot_suite

Native test suite exercising the pure Rust-compiled `text_kit.wasm` library imported via `## Wasm`
(`polyglot/wasm/text_kit`) and wrapped by `polyglot/text` under `Only: alloc`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `polyglot` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Tests

### `test_slugify_and_words() -> bool`

Verifies slugify and word counting over guest linear memory via lifted `text_kit.wasm`.

### `test_levenshtein_and_fnv1a() -> bool`

Verifies Levenshtein edit distance and FNV-1a hashing via lifted `text_kit.wasm`.
