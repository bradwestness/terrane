# std/net/dns

Z3-verified RFC 1035/3596 IPv4 (`A`) and IPv6 (`AAAA`) DNS codec, RFC 4291/5952 IPv6 address
parser/formatter, `/etc/hosts` & `/etc/resolv.conf` parsers, and native UDP DNS resolver built
on `net.udp_exchange_timeout` with zero libc dependencies.

## Permissions
- Only: `alloc, fs, net`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Topology
```mermaid
flowchart LR
    dns["std/net/dns"] -->|pure| std_core["std/core"]
    dns -->|alloc| std_alloc["std/alloc"]
```

## Limits
- Wasm size: <= 24 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked

## Behavior

### `format_ipv4(ip_u32: int) -> bytes`

Formats a host-order IPv4 integer (`0..=4294967295`) into dotted-quad ASCII (`"a.b.c.d"`),
returning `""` if out of range.

- Returns `len(result) >= 0`

| ip_u32 | returns |
| --- | --- |
| 2130706433 | "127.0.0.1" |
| 16843009 | "1.1.1.1" |
| 0 | "0.0.0.0" |
| -1 | "" |

### `build_a_query(txid: int, hostname: bytes) -> bytes`

Encodes a standard RFC 1035 recursive (`RD=1`) `A`-record (`TYPE=1, CLASS=1`) DNS query packet
for `hostname` with transaction ID `txid & 0xFFFF`. Returns empty bytes if `hostname` is empty,
exceeds 253 bytes, or has an empty/overlong (`> 63`) or invalid label.

- Returns `len(result) >= 0`

| txid | hostname | returns |
| --- | --- | --- |
| 1 | "" | "" |
| 1 | "a..b" | "" |

### `parse_a_response(resp: bytes, expected_txid: int) -> int`

Parses an RFC 1035 DNS response `resp` matching `expected_txid & 0xFFFF`, `QR=1`, and `RCODE=0`,
safely skipping the question section and any DNS label compression pointers (`0xC0`), and returns
the first IPv4 `A` (`TYPE=1, CLASS=1, RDLENGTH=4`) address in host byte order or `-1` on error.

- Returns `result >= -1 and result <= 4294967295`

| resp | expected_txid | returns |
| --- | --- | --- |
| "" | 1 | -1 |
| "short" | 1 | -1 |

### `lookup_hosts_file(hosts_raw: bytes, hostname: bytes) -> int`

Scans `/etc/hosts`-formatted text `hosts_raw` (ignoring `#` comments) for a case-insensitive
hostname alias match and returns its IPv4 address in host byte order, or `-1` if absent.

- Returns `result >= -1 and result <= 4294967295`

| hosts_raw | hostname | returns |
| --- | --- | --- |
| "127.0.0.1 localhost mybox\n" | "MYBOX" | 2130706433 |
| "# 10.0.0.1 hidden\n10.0.0.2 api.local\n" | "api.local" | 167772162 |
| "# 10.0.0.1 hidden\n" | "hidden" | -1 |

### `parse_resolv_conf(conf_raw: bytes) -> int`

Extracts the first valid IPv4 `nameserver <ip>` address from `/etc/resolv.conf` text `conf_raw`,
or `-1` if none is present.

- Returns `result >= -1 and result <= 4294967295`

| conf_raw | returns |
| --- | --- |
| "# comment\nnameserver 1.1.1.1\nnameserver 8.8.8.8\n" | 16843009 |
| "nameserver ::1\nnameserver 9.9.9.9\r\n" | 151587081 |
| "# empty\n" | -1 |

### `resolve_ipv4_via(hostname: bytes, ns_ip: int, ns_port: int) -> int`

Resolves `hostname` via a direct RFC 1035 UDP `A`-record query to `(ns_ip, ns_port)` using
`net.udp_exchange`, returning a host-order IPv4 integer (`0..=4294967295`) or `-1` on error.

- Returns `result >= -1 and result <= 4294967295`

### `resolve_ipv4_via_timeout(hostname: bytes, ns_ip: int, ns_port: int, timeout_ms: int) -> int`

Resolves `hostname` via a direct RFC 1035 UDP `A`-record query to `(ns_ip, ns_port)` bounded by
`timeout_ms` (`1..=60000` ms) using `net.udp_exchange_timeout`, returning a host-order IPv4
integer (`0..=4294967295`) or `-1` on timeout or error.

- Returns `result >= -1 and result <= 4294967295`

### `resolve_ipv4(hostname: bytes) -> int`

Resolves `hostname` to a host-order IPv4 integer (`0..=4294967295`) by checking IPv4 literals /
`"localhost"`, `/etc/hosts` (or Windows `hosts`), and finally an RFC 1035 UDP DNS query to the
configured `/etc/resolv.conf` nameserver (defaulting to `1.1.1.1:53`). Returns `-1` on failure.

- Returns `result >= -1 and result <= 4294967295`

### `resolve_ipv4_timeout(hostname: bytes, timeout_ms: int) -> int`

Like `resolve_ipv4`, but bounds any outbound UDP DNS exchange by `timeout_ms` (`1..=60000` ms)
so stalled nameservers cannot hang worker threads.

- Returns `result >= -1 and result <= 4294967295`

### `parse_ipv6(s: bytes) -> bytes`

Parses an RFC 4291 / RFC 5952 IPv6 address literal (supporting `::` zero compression and
IPv4-mapped `::ffff:a.b.c.d`) into a 16-byte big-endian network-order address, or returns empty
bytes `""` on invalid input.

- Returns `len(result) == 0 or len(result) == 16`

| s | returns |
| --- | --- |
| "" | "" |
| ":::" | "" |
| "127.0.0.1" | "" |

### `format_ipv6(ip16: bytes) -> bytes`

Formats a 16-byte big-endian IPv6 address into canonical lowercase RFC 5952 ASCII (compressing
the longest run of 2 or more consecutive zero 16-bit groups with `::`). Returns `""` if
`len(ip16) != 16`.

- Returns `len(result) >= 0`

| ip16 | returns |
| --- | --- |
| "" | "" |

### `build_aaaa_query(txid: int, hostname: bytes) -> bytes`

Encodes an RFC 3596 recursive (`RD=1`) `AAAA`-record (`TYPE=28, CLASS=1`) DNS query packet for
`hostname` with transaction ID `txid & 0xFFFF`. Returns empty bytes on invalid hostname.

- Returns `len(result) >= 0`

| txid | hostname | returns |
| --- | --- | --- |
| 1 | "" | "" |

### `parse_aaaa_response(resp: bytes, expected_txid: int) -> bytes`

Parses an RFC 3596 DNS response matching `expected_txid & 0xFFFF`, `QR=1`, and `RCODE=0`, and
returns the first IPv6 `AAAA` (`TYPE=28, CLASS=1, RDLENGTH=16`) address as 16 big-endian bytes,
or empty bytes `""` on error.

- Returns `len(result) == 0 or len(result) == 16`

| resp | expected_txid | returns |
| --- | --- | --- |
| "" | 1 | "" |

### `lookup_hosts_file_ipv6(hosts_raw: bytes, hostname: bytes) -> bytes`

Scans `/etc/hosts`-formatted text `hosts_raw` (ignoring `#` comments) for a case-insensitive
hostname alias match mapped to an IPv6 address and returns its 16-byte big-endian address,
or empty bytes `""` if absent.

- Returns `len(result) == 0 or len(result) == 16`

### `resolve_ipv6_via_timeout(hostname: bytes, ns_ip: int, ns_port: int, timeout_ms: int) -> bytes`

Resolves `hostname` via a direct RFC 3596 UDP `AAAA`-record query to `(ns_ip, ns_port)` bounded
by `timeout_ms` (`1..=60000` ms), returning a 16-byte IPv6 address or empty bytes on error.

- Returns `len(result) == 0 or len(result) == 16`

### `resolve_ipv6_timeout(hostname: bytes, timeout_ms: int) -> bytes`

Resolves `hostname` to a 16-byte IPv6 address by checking IPv6 literals, `/etc/hosts` (or
Windows `hosts`), and an RFC 3596 UDP `AAAA` DNS query bounded by `timeout_ms`.

- Returns `len(result) == 0 or len(result) == 16`

### `resolve_ipv6(hostname: bytes) -> bytes`

Resolves `hostname` to a 16-byte IPv6 address using the default 3-second UDP DNS timeout.

- Returns `len(result) == 0 or len(result) == 16`
