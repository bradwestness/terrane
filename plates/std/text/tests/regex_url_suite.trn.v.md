# std/text/tests/regex_url_suite

Native unit tests for `std/text/regex` (Thompson NFA matching, classes, alternation, groups,
bounded `{n,m}`, anchors, find/replace, and adversarial ReDoS immunity) and `std/text/url`
(RFC 3986 IPv6/port/userinfo/query/fragment parsing & formatting plus form/query codecs).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 512 KB
- Fuel: <= 750,000
- Overflow: checked

## Tests

### `test_linear_regex_and_url() -> bool`

Verifies Thompson NFA regex features, adversarial `(a+)+b` ReDoS immunity, `regex_find`/
`regex_replace_all`, and RFC 3986 URL + query/form round-trips.
