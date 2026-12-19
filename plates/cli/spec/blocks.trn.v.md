# cli/spec/blocks

Self-hosted scenario block hydrators for `### Case`, `### Examples`, `### State Machine`,
`### Simulate`, `#### Fuzz` / `#### Property`, and `## Sequence` blocks inside `.trn.v.md`
specifications.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_case_block(md: bytes, callee_off: int, callee_len: int, param_names_nl: bytes, param_cnt: int, label_off: int, label_len: int, start_line: int, items_tbl: buf, item_cnt: int, const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Hydrates a `### Case` block's bullets and fenced code blocks into `[0x00][1][TypedCallScenario TLV]` or `[0x01][u32_le line][utf8_msg]`.

- Given `0 <= callee_off <= len(md) and 0 <= callee_len <= len(md) - callee_off and callee_len <= 4096 and 0 <= param_cnt <= 32 and label_off >= -1 and label_len >= 0 and label_len <= 4096 and 0 <= item_cnt <= 128 and len(items_tbl) >= 512 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`

### `parse_example_row(md: bytes, callee_off: int, callee_len: int, param_cnt: int, row_off: int, row_len: int, line_no: int, cols_tbl: buf, col_cnt: int, const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Hydrates a single `### Examples` table data row into `[0x00][1][TypedCallScenario TLV]` or `[0x01][u32_le line][utf8_msg]`.

- Given `0 <= callee_off <= len(md) and 0 <= callee_len <= len(md) - callee_off and callee_len <= 4096 and 0 <= param_cnt <= 32 and 0 <= row_off <= len(md) and 0 <= row_len <= len(md) - row_off and row_len <= 65536 and 0 <= col_cnt <= 64 and len(cols_tbl) >= 128 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`

### `parse_sm_block(md: bytes, callee_off: int, callee_len: int, param_cnt: int, start_line: int, has_diagram: bool, bullets_tbl: buf, bullet_cnt: int, init_tbl: buf, init_cnt: int, term_tbl: buf, term_cnt: int, edge_tbl: buf, edge_cnt: int) -> bytes`

Hydrates a `### State Machine` block and validates its Mermaid `stateDiagram-v2` transitions into `[0x00][3][StateMachineScenario TLV]` or `[0x01][u32_le line][utf8_msg]`.

- Given `0 <= callee_off <= len(md) and 0 <= callee_len <= len(md) - callee_off and callee_len <= 4096 and 0 <= param_cnt <= 32 and 0 <= bullet_cnt <= 32 and len(bullets_tbl) >= 96 and 0 <= init_cnt <= 64 and len(init_tbl) >= 128 and 0 <= term_cnt <= 64 and len(term_tbl) >= 128 and 0 <= edge_cnt <= 256 and len(edge_tbl) >= 1536`
- Returns `len(result) >= 1`

### `parse_simulate_bullet_block(md: bytes, callee_off: int, callee_len: int, param_cnt: int, seeds: int, seed_start: int, bullet_off: int, bullet_len: int, line_no: int, given_cnt: int, givens_tlv: bytes, const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Hydrates a single `### Simulate` rule bullet (with optional `- Given ...` pre-state TLV) into `[0x00][4][SimulateScenario TLV]` or `[0x01][u32_le line][utf8_msg]`.

- Given `0 <= callee_off <= len(md) and 0 <= callee_len <= len(md) - callee_off and callee_len <= 4096 and 0 <= param_cnt <= 32 and 0 <= bullet_off <= len(md) and 0 <= bullet_len <= len(md) - bullet_off and bullet_len <= 65536 and 0 <= given_cnt <= 64 and len(givens_tlv) <= 65536 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`

### `parse_simulate_let_block(md: bytes, callee_off: int, callee_len: int, seeds: int, seed_start: int, start_line: int, given_cnt: int, givens_tlv: bytes, items_tbl: buf, item_cnt: int) -> bytes`

Hydrates a `#### Simulate` block with immutable `let <ident> = <expr>` bindings and general boolean property rules into `[0x00][9][SimulateBlock TLV]` or `[0x01][u32_le line][utf8_msg]`.

- Given `0 <= callee_off <= len(md) and 0 <= callee_len <= len(md) - callee_off and callee_len <= 4096 and 0 <= given_cnt <= 64 and len(givens_tlv) <= 65536 and 0 <= item_cnt <= 64 and len(items_tbl) >= 384`
- Returns `len(result) >= 1`

### `parse_fuzz_bullet_block(md: bytes, callee_off: int, callee_len: int, bullet_off: int, bullet_len: int, line_no: int, hdr_tlv: bytes) -> bytes`

Hydrates a single `#### Fuzz` / `#### Property` rule bullet using the raw payload of `spec_verify::parse_property_heading` (`hdr_tlv`) into `[0x00][2|7][Property/AlgebraicProperty TLV]` or `[0x01][u32_le line][utf8_msg]`.

- Given `0 <= callee_off <= len(md) and 0 <= callee_len <= len(md) - callee_off and callee_len <= 4096 and 0 <= bullet_off <= len(md) and 0 <= bullet_len <= len(md) - bullet_off and bullet_len <= 65536 and len(hdr_tlv) >= 9`
- Returns `len(result) >= 1`

### `hydrate_sequence_block(md: bytes, label_off: int, label_len: int, seed_off: int, seed_len: int, seed_line: int, steps_tbl: buf, step_cnt: int, const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Hydrates a `## Sequence` Mermaid diagram scenario into `[0x00][6][SequenceScenario TLV]` or `[0x01][u32_le line][utf8_msg]`.

- Given `label_off >= -1 and label_len >= 0 and label_len <= 4096 and seed_off >= -1 and seed_len >= 0 and seed_len <= 1024 and 0 <= step_cnt <= 64 and len(steps_tbl) >= 576 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`
