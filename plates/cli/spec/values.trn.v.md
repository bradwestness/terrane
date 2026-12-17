# cli/spec/values

Typed value, constant-resolution, UTF-8 validation, `seed`, and `stdout` parsing helpers
for `cli/spec`, resolving `TAG_IDENT` references against `## Constants` over `compiler/spec_values`.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `is_valid_utf8(src: bytes, start: int, length: int) -> bool`

Returns `true` iff `src[start..start+length]` is valid RFC 3629 UTF-8.

- Given `0 <= start <= len(src) and 0 <= length <= len(src) - start`

| src | start | length | returns |
| --- | --- | --- | --- |
| "hello" | 0 | 5 | true |
| b"\xc3\xa9" | 0 | 2 | true |
| b"\xff" | 0 | 1 | false |
| b"\xed\xa0\x80" | 0 | 3 | false |

### `parse_u64_clean(raw: bytes) -> buf`

Strips ASCII whitespace, `_`, and `,` and parses an unsigned 64-bit integer (clamped to signed `0..=i64::MAX` or raw bit pattern). Returns `[1, val]` on success or `[0, 0]` on error.

- Given `len(raw) <= 1024`
- Returns `len(result) == 2`

| raw | returns |
| --- | --- |
| "42" | [1, 42] |
| " 1_000,000 " | [1, 1000000] |
| "-5" | [0, 0] |
| "abc" | [0, 0] |

### `resolve_case_value(raw: bytes, const_pool: bytes, const_tbl: buf, const_cnt: int, allow_file: bool) -> bytes`

Parses `raw` via `compiler/spec_values::parse_value_tlv` and resolves all `TAG_IDENT` references against `const_tbl[0..const_cnt]`. Returns `[0x00][resolved_tlv...]` on success or `[0x01][utf8_error...]` on failure.

- Given `len(raw) <= 65536 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`

### `resolve_stdout_value(raw: bytes, const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Parses a `stdout` cell (`"..."`, `'...'`, `@file(...)`, or UTF-8 `bytes` constant) and validates UTF-8. Returns `[0x00][resolved_tlv...]` on success or `[0x01][utf8_error...]` on failure.

- Given `len(raw) <= 65536 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`

### `parse_seed_or_const(raw: bytes, const_pool: bytes, const_tbl: buf, const_cnt: int) -> buf`

Parses a non-negative `seed` literal or integer constant reference. Returns `[1, seed_bits]` on success or `[0, 0]` on error.

- Given `len(raw) <= 1024 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) == 2`

### `build_int_consts_tlv(const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Encodes all integer constants from `const_tbl[0..const_cnt]` into `[u32_le cnt]([u16_le klen][key][i64_le val])*` for `parse_simulate_heading` and `parse_property_heading`.

- Given `0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 4`

### `build_sexpr_consts_tlv(const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Encodes all scalar/UTF-8 string constants from `const_tbl[0..const_cnt]` into `([u32_le klen][key][u32_le rlen][sexpr_atom])*` for `plate_linker::substitute_sexpr_consts`.

- Given `0 <= const_cnt <= 128 and len(const_tbl) >= 512`
