# std/http/hpack

Z3-verified RFC 7541 HPACK header compression & decompression (`huffman_encode`, `huffman_decode`,
`hpack_table_new`, `hpack_table_set_max_size`, `hpack_encode`, `hpack_decode`) implementing the
complete 61-entry static table, RFC 7541 Appendix B canonical Huffman codec, bounded dynamic
table with automatic FIFO eviction, and HPACK bomb protection (`<= 64 KB` dynamic table &
`<= 64 KB` decoded header list).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 28 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `huffman_encode(src: bytes) -> bytes`

Encodes `src` using the RFC 7541 Appendix B static Huffman code padded with 1-bits to the next
byte boundary.

- Returns `len(result) >= 0`

### `huffman_decode(src: bytes) -> HpackBytes`

Decodes RFC 7541 Appendix B Huffman-encoded bytes `src`, rejecting invalid EOS symbols, overlong
padding (`> 7` bits), non-1 padding bits, or output exceeding 64 KB.

### `huffman_decode_slice_into(src: bytes, off: int, slen: int, dst: bytes, dst_off: int, dst_cap: int) -> int`

Zero-allocation RFC 7541 Appendix B Huffman decoder over `src[off..off+slen)`, writing decoded bytes
directly into `dst[dst_off..dst_off+dst_cap)` and returning the decoded byte count (`>= 0`) or `-1`
on invalid EOS, padding, or capacity overflow.

- Given `off >= 0 and slen >= 0 and off <= len(src) and slen <= len(src) - off and dst_off >= 0 and dst_cap >= 0 and dst_off <= len(dst) and dst_cap <= len(dst) - dst_off`
- When `slen == 0`, returns `result == 0`
- When `slen > 0 and dst_cap == 0`, returns `result == -1`
- Returns `result == -1 or (result >= 0 and result <= dst_cap)`

### `hpack_table_new(max_size: int) -> HpackTable`

Allocates a bounded HPACK dynamic table with maximum size clamped to `[0, 65536]` bytes (RFC 7541
default is `4096`).

### `hpack_table_set_max_size(tbl: HpackTable, new_max: int) -> bool`

Updates the dynamic table maximum size (clamped to `[0, tbl.hard_max_size]`), evicting oldest
entries until `tbl.cur_size <= tbl.max_size`. Returns `false` if `new_max < 0` or exceeds
`tbl.hard_max_size`.

### `hpack_decode(tbl: HpackTable, block: bytes) -> HpackDecoded`

Decodes an RFC 7541 header block fragment `block` against `tbl`, updating the dynamic table for
indexed literals and dynamic table size updates, and returns normalized `name: value\n` lines in
`HpackDecoded { ok, headers }`. Rejects invalid indices, malformed varints/Huffman strings,
size updates after header fields, and oversized header lists.

### `hpack_encode(tbl: HpackTable, headers: bytes, use_huffman: bool) -> bytes`

Encodes newline-delimited `name: value\n` header lines (including HTTP/2 pseudo-headers such as
`:method`, `:path`, `:scheme`, `:authority`, `:status`) into an RFC 7541 HPACK header block
fragment using static/dynamic indexed hits, name-indexed literals, and optional Huffman coding.

- Returns `len(result) >= 0`
