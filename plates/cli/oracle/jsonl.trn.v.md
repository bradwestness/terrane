# cli/oracle/jsonl

Pure-allocation (`Only: alloc`), Z3-verified JSONL request parser, dense shaped RL/GRPO reward
calculator (`0..=10000` basis points -> `0.0000`..`1.0000`), and structured JSONL result formatter
for `terrane oracle eval`.

## Constants
- `STAGE_OK = 0`
- `STAGE_PARSE = 1`
- `STAGE_SPEC_PARSE = 2`
- `STAGE_LINK = 3`
- `STAGE_CHECK = 4`
- `STAGE_CAPABILITY = 5`
- `STAGE_OVERLAY = 6`
- `STAGE_PROOF = 7`
- `STAGE_WASM = 8`
- `STAGE_SCENARIO = 9`
- `STAGE_VACUITY = 10`
- `STAGE_IO = 11`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `stage_name(stage_code: int) -> bytes`

Maps an integer verification stage code (`STAGE_OK = 0` .. `STAGE_IO = 11`) to its canonical
lowercase JSON stage string (`"ok"`, `"parse"`, `"spec_parse"`, `"link"`, `"check"`,
`"capability"`, `"overlay"`, `"proof"`, `"wasm"`, `"scenario"`, `"vacuity"`, `"io"`).

- Returns `len(result) >= 2`

| stage_code | returns |
| --- | --- |
| 0 | "ok" |
| 1 | "parse" |
| 4 | "check" |
| 5 | "capability" |
| 7 | "proof" |
| 10 | "vacuity" |
| 11 | "io" |

### `compute_shaped_reward_bps(stage_code: int, proved: int, total: int, passed: bool) -> int`

Computes a deterministic shaped RL reward in integer basis points (`0..=10000`, representing
`0.0000`..`1.0000`) from the failing/passing stage and Z3 proof fraction `(proved, total)`.

- Returns `0 <= result and result <= 10000`
- When `passed == true`, returns `result == 10000`
- When `passed == false and stage_code == 1`, returns `result == 0`

| stage_code | proved | total | passed | returns |
| --- | --- | --- | --- | --- |
| 0 | 10 | 10 | true | 10000 |
| 1 | 0 | 0 | false | 0 |
| 5 | 0 | 0 | false | 1500 |
| 6 | 0 | 0 | false | 2500 |
| 7 | 0 | 4 | false | 3000 |
| 7 | 2 | 4 | false | 5500 |
| 7 | 3 | 4 | false | 6750 |
| 8 | 4 | 4 | false | 8000 |
| 9 | 4 | 4 | false | 8500 |
| 10 | 4 | 4 | false | 9500 |

### `format_bps_decimal(bps: int) -> bytes`

Formats integer basis points (`0..=10000`, clamped) as a fixed 4-decimal-place JSON number string
(`"0.0000"` through `"1.0000"`).

- Returns `len(result) == 6`

| bps | returns |
| --- | --- |
| 0 | "0.0000" |
| 1500 | "0.1500" |
| 5500 | "0.5500" |
| 9500 | "0.9500" |
| 10000 | "1.0000" |

### `parse_oracle_req(line: bytes) -> OracleReq`

Parses one JSONL request object line extracting optional `id`, `spec`, `spec_path`, `code`,
`code_path`, `mode`, and `overflow` fields with full JSON string unescaping (`\n`, `\r`, `\t`,
`\"`, `\\`, `\uXXXX`). Sets `result.ok == false` with `result.err` on malformed JSON.

- Unchecked: `returns structured OracleReq with escaped JSON string fields; covered by oracle_suite and E2E Suite 79`

### `format_oracle_result_jsonl(id: bytes, passed: bool, stage_code: int, proved: int, total: int, wasm_bytes: int, scenarios: int, elapsed_ms: int, err: bytes, witness_json: bytes) -> bytes`

Formats one newline-terminated JSONL reward record containing `id`, `passed`, `stage`, `reward`,
`proved`, `total`, `wasm_bytes`, `scenarios`, `elapsed_ms`, `error`, and optional `witness`.

- Returns `len(result) >= 2`
