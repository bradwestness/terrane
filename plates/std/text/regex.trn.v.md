# std/text/regex

Z3-bounded, **linear-time Thompson NFA** regular expression engine (`Only: alloc`) that is
mathematically immune to catastrophic backtracking (ReDoS-impossible by construction).

Supports literals, escapes (`\d`/`\D`, `\w`/`\W`, `\s`/`\S`, `\n`, `\r`, `\t`, `\.`, `\\`, etc.),
wildcard `.`, character classes `[a-z0-9_-]` and negated classes `[^...]`, alternation `|`,
grouping `(...)`, quantifiers `*`, `+`, `?`, `{n}`, `{n,}`, `{n,m}`, and anchors `^` / `$`
within a strict 128-state NFA ceiling (`MAX_STATES = 128`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Guidance
- Linear-time Thompson NFA regex engine (`Only: alloc`) guaranteed free of catastrophic ReDoS backtracking.

## Behavior

### `regex_compile(pattern: bytes) -> Regex`

Compiles `pattern` into a bounded Thompson NFA (`<= 128` states, `<= 32` custom character classes).
Returns `ok = false` on syntax errors or when the pattern exceeds the state/class budget.

### `regex_is_valid(re: Regex) -> bool`

Returns `true` iff `re` compiled cleanly.

### `regex_is_match(re: Regex, text: bytes) -> bool`

Runs a single-pass lock-step Thompson NFA simulation over `text` (`O(states * len(text))` worst-case
time, zero backtracking) and returns `true` iff `re` matches anywhere in `text` (honoring `^`/`$`).

### `regex_full_match(re: Regex, text: bytes) -> bool`

Returns `true` iff `re` matches the entire byte slice `text` from index `0` to `len(text)`.

### `regex_find(re: Regex, text: bytes, from_pos: int) -> RegexMatch`

Finds the leftmost-longest match of `re` in `text` starting at or after `from_pos`.

### `regex_replace_all(re: Regex, text: bytes, replacement: bytes) -> bytes`

Replaces all non-overlapping matches of `re` in `text` with `replacement`.

### `regex_match_pattern(pattern: bytes, text: bytes) -> bool`

Compiles `pattern` and returns `regex_is_match(re, text)` (`false` if `pattern` is invalid).

| pattern | text | returns |
| --- | --- | --- |
| "^[a-z]+-[0-9]{2,4}$" | "prod-2025" | true |
| "^[a-z]+-[0-9]{2,4}$" | "prod-9" | false |
| "(cat|dog)s?" | "my dogs!" | true |
| "(a+)+b" | "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaac" | false |
