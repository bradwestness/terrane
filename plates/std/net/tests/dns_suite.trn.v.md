# std/net/tests/dns_suite

Native Terrane unit tests for `std/net/dns` covering RFC 1035 query encoding, compressed-name
response parsing, CNAME-then-A skipping, RCODE/txid rejection, `/etc/hosts`, and `/etc/resolv.conf`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/net` (allow: `alloc`)

## Limits
- Wasm size: <= 28 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked

## Tests

### `test_dns_query_and_compressed_a_response() -> bool`

Encodes an RFC 1035 query for `"api.example.com"` and parses a compressed-pointer DNS response
(including a CNAME record followed by an `A` record), verifying exact IPv4 extraction and txid/RCODE rejection.

### `test_hosts_and_resolv_conf_parsing() -> bool`

Exercises `/etc/hosts` comment stripping and case-insensitive alias matching plus `/etc/resolv.conf`
IPv4 nameserver selection (skipping IPv6 entries).

### `test_ipv6_parse_format_and_aaaa_dns() -> bool`

Verifies RFC 4291/5952 IPv6 parsing and canonical formatting (`::`, `::1`, `2001:db8::1`,
`::ffff:127.0.0.1`, invalid inputs), RFC 3596 `AAAA` query/response codecs, and IPv6 `/etc/hosts` lookup.
