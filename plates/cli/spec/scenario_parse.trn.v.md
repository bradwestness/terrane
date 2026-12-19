# cli/spec/scenario_parse

Self-hosted parser for VerifiedMark stateful host fixture scenarios (`#### Scenario:`) and
`#### Simulate` pre-state `- Given` clauses over `SimDb`, `SimFs`, `SimHttp`, and virtual `clock`.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_stateful_scenario(md: bytes, owner_off: int, owner_len: int, label_off: int, label_len: int, start_line: int, bullets_tbl: buf, bullet_cnt: int, exp_tbl: buf, exp_cnt: int, const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Parses a `#### Scenario:` block's `- Given` / `- When` / `- Then` bullets (including virtual
`clock`, `advance_clock`, mid-scenario `- Given`, `fs[...] is absent`, `http ... -> timeout`,
`stdout contains`, scoped HTTP request counts `was called <N> times [in last call]`, and
modeled `fails with "<fault>"` assertions)
into a canonical `StatefulScenario` TLV (`[0x00][tlv...]`) or structured error
(`[0x01][u32_le line][utf8_msg...]`).

- Given `0 <= owner_off <= len(md) and 0 <= owner_len <= len(md) - owner_off and owner_len <= 4096 and label_off >= -1 and label_len >= 0 and label_len <= 4096 and 0 <= bullet_cnt <= 128 and len(bullets_tbl) >= 384 and 0 <= exp_cnt <= 128 and len(exp_tbl) >= 384 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`

### `parse_simulate_given_bullet(md: bytes, bul_off: int, bul_len: int, line_no: int, const_pool: bytes, const_tbl: buf, const_cnt: int) -> bytes`

Parses a single `- Given` pre-state bullet inside `#### Simulate` (rejecting `seed = ...` per
VerifiedMark Core §8.5) into `[0x00][ScenarioSetup TLV]` or `[0x01][u32_le line][utf8_msg...]`.

- Given `0 <= bul_off <= len(md) and 0 <= bul_len <= len(md) - bul_off and bul_len <= 65536 and 0 <= const_cnt <= 128 and len(const_tbl) >= 512`
- Returns `len(result) >= 1`
