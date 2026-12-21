# polyglot/text

Pure `Only: alloc` Terrane wrapper around the Rust-compiled `text_kit.wasm` library imported via
`## Wasm` (`polyglot/wasm/text_kit`). Proves capability isolation (zero `io`/`fs` permissions
required) and executes VerifiedMark example tables directly against the lifted Rust code.

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 25,000,000
- Overflow: checked

## Behavior

### `slugify_text(text: bytes) -> bytes`

Converts `text` into a lowercase hyphenated URL slug by invoking the lifted Rust `text_kit.wasm`
library's `slugify` export over guest linear memory.

| text | returns |
| --- | --- |
| "Hello, Terrane World!" | "hello-terrane-world" |
| "  Polyglot   Wasm + Native AOT  " | "polyglot-wasm-native-aot" |
| "" | "" |

### `count_words(text: bytes) -> int`

Counts whitespace-delimited words in `text` via the lifted Rust `text_kit.wasm` library.

- Returns `result >= 0`

| text | returns |
| --- | --- |
| "one two three" | 3 |
| "  spaced   out  " | 2 |
| "" | 0 |

### `edit_distance(a: bytes, b: bytes) -> int`

Computes exact Levenshtein edit distance between `a` and `b` via the lifted Rust `text_kit.wasm`
library.

- Returns `result >= 0`

| a | b | returns |
| --- | --- | --- |
| "kitten" | "sitting" | 3 |
| "terrane" | "terrane" | 0 |
| "wasm" | "native" | 5 |

### `hash_fnv1a(text: bytes) -> int`

Computes the unsigned 32-bit FNV-1a hash of `text` via the lifted Rust `text_kit.wasm` library.

- Returns `result >= 0`

| text | returns |
| --- | --- |
| "" | 2166136261 |
| "terrane" | 1272531180 |
