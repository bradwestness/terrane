# ext/quic/codec

RFC 9000 QUIC v1 variable-length integer codec (`varint_decode`, `varint_encode`, `varint_push`,
`varint_len`), packet number reconstruction (`decode_pn`), server transport parameters encoder
(`encode_server_transport_params`), and RFC 9001 packet & header protection
(`derive_initial_secrets`, `derive_packet_keys`, `hp_mask`, `unprotect_and_open_packet`,
`build_protected_long_pkt`, `build_protected_short_pkt`) for `TLS_AES_128_GCM_SHA256` (`0x1301`),
`TLS_AES_256_GCM_SHA384` (`0x1302`), and `TLS_CHACHA20_POLY1305_SHA256` (`0x1303`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/crypto` (allow: `alloc`)
- `ext/tls` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Behavior

### `varint_len(v: int) -> int`

Returns the encoded byte length (`1`, `2`, `4`, or `8`) of RFC 9000 variable-length integer `v`,
or `0` if `v < 0` or `v > 4611686018427387903`.

- Returns `result == 0 or result == 1 or result == 2 or result == 4 or result == 8`
- When `v >= 0 and v <= 63`, returns `result == 1`
- When `v < 0`, returns `result == 0`

### `varint_encode(v: int) -> bytes`

Encodes RFC 9000 variable-length integer `v` (`0..=4611686018427387903`) into 1, 2, 4, or 8 bytes.
Returns empty bytes on out-of-range `v`.

- Returns `len(result) <= 8`
- When `v >= 0 and v <= 63`, returns `len(result) == 1`
- When `v < 0`, returns `len(result) == 0`

### `varint_push(out: std/alloc/str_buf::StrBuf, v: int) -> int`

Appends the RFC 9000 variable-length integer encoding of `v` onto `out` and returns the number
of bytes appended (`1`, `2`, `4`, or `8`), or `0` if `v` is out of range.

- Returns `result == 0 or result == 1 or result == 2 or result == 4 or result == 8`
- When `v >= 0 and v <= 63`, returns `result == 1`
- When `v < 0`, returns `result == 0`

### `varint_decode(data: bytes, off: int) -> VarInt`

Decodes an RFC 9000 variable-length integer starting at `data[off..]`, returning
`VarInt { ok, val, next_off }`.

- When `off < 0 or off >= len(data)`, returns `result.ok == false`
- Returns `not result.ok or (result.val >= 0 and result.next_off > off and result.next_off <= len(data))`

### `decode_pn(largest_pn: int, trunc_pn: int, pn_nbits: int) -> int`

Reconstructs the full 62-bit packet number from truncated wire value `trunc_pn` of width
`pn_nbits` (`8`, `16`, `24`, or `32`) given `largest_pn` per RFC 9000 Appendix A.3.

- Returns `result >= 0`

| largest_pn | trunc_pn | pn_nbits | returns |
| --- | --- | --- | --- |
| 2821664998 | 39730 | 16 | 2821692210 |

### `derive_packet_keys(cipher_suite: int, secret: bytes) -> PacketKeys`

Derives QUIC v1 AEAD `key`, 12-byte `iv`, and header-protection key `hp` from TLS 1.3 traffic
`secret` using RFC 9001 Section 5.1 labels `"quic key"`, `"quic iv"`, and `"quic hp"`.

- When `len(secret) != 32 and len(secret) != 48`, returns `result.ok == false`
- When `cipher_suite == 4865 and len(secret) == 32`, returns `result.ok == true`

### `derive_initial_secrets(dcid: bytes) -> InitialSecrets`

Derives RFC 9001 Section 5.2 QUIC v1 client and server Initial packet protection keys from
client Destination Connection ID `dcid` using the RFC 9001 v1 Initial salt.

- Returns `result.client.ok == true and result.server.ok == true`

### `hp_mask(cipher_suite: int, hp_key: bytes, sample16: bytes) -> bytes`

Computes the 5-byte RFC 9001 Section 5.4 header protection mask from `hp_key` and 16-byte
ciphertext `sample16` using AES-128-ECB (`0x1301`), AES-256-ECB (`0x1302`), or ChaCha20 (`0x1303`).

- When `len(sample16) != 16`, returns `len(result) == 0`
- When `cipher_suite == 4865 and len(hp_key) == 16 and len(sample16) == 16`, returns `len(result) == 5`
- Returns `len(result) == 0 or len(result) == 5`

### `unprotect_and_open_packet(pkt: bytes, off: int, end_pos: int, keys: PacketKeys, largest_pn: int, dcid_len: int) -> OpenedPkt`

Removes QUIC v1 header protection and authenticates/decrypts one Long Header (Initial/Handshake)
or Short Header (1-RTT) packet at `pkt[off..end_pos]`, returning `OpenedPkt` with `next_off`
pointing to any coalesced subsequent packet in the same UDP datagram.

- When `off < 0 or end_pos <= off or end_pos > len(pkt)`, returns `result.ok == false`
- Returns `not result.ok or (result.pn >= 0 and result.next_off >= off and result.next_off <= end_pos)`

### `build_protected_long_pkt(pkt_type: int, dcid: bytes, scid: bytes, token: bytes, pn: int, payload: bytes, keys: PacketKeys, pad_to: int) -> bytes`

Constructs, AEAD-seals, and header-protects a QUIC v1 Long Header packet (`pkt_type == 0`
Initial or `pkt_type == 2` Handshake) with 2-byte packet number and optional zero padding up to
`pad_to` bytes. Returns empty bytes on invalid parameters.

- When `not keys.ok or pn < 0`, returns `len(result) == 0`
- When `keys.ok and keys.cipher_suite == 4865 and len(keys.key) == 16 and len(keys.iv) == 12 and len(keys.hp) == 16 and (pkt_type == 0 or pkt_type == 2) and pn >= 0 and len(dcid) <= 20 and len(scid) <= 20 and len(token) <= 64 and len(payload) <= 1024`, returns `len(result) >= 20`

### `build_protected_short_pkt(dcid: bytes, pn: int, payload: bytes, keys: PacketKeys) -> bytes`

Constructs, AEAD-seals, and header-protects a QUIC v1 1-RTT Short Header packet (`0x40`) with
2-byte (for `pn < 32768`) or 4-byte packet number. Returns empty bytes on invalid parameters.

- When `not keys.ok or pn < 0`, returns `len(result) == 0`
- When `keys.ok and keys.cipher_suite == 4865 and len(keys.key) == 16 and len(keys.iv) == 12 and len(keys.hp) == 16 and pn >= 0 and len(dcid) <= 20 and len(payload) <= 1024`, returns `len(result) >= 20`

### `encode_server_transport_params(orig_dcid: bytes, init_scid: bytes, max_idle_ms: int, max_data: int, max_stream_data: int, max_streams_bidi: int, max_streams_uni: int) -> bytes`

Encodes RFC 9000 Section 18 server `quic_transport_parameters` (TLS extension `0x0039`) with
`original_destination_connection_id`, `initial_source_connection_id`, idle timeout,
`max_udp_payload_size`, and stream/connection flow-control limits.

- Returns `len(result) > 0`
