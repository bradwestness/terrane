# ext/decision/core

Pure (`Only: alloc`), Z3-verified closed-world decision gating kernel, choice table, fixed-point
basis-point (`0..=10000` bps) probability/logprob parsers, numerically stable `softmax` converter,
RFC 8259 audit JSON serializer, pluggable `ScorerFn` closure contract, and offline mock scorers.

## Constants
- `OUTCOME_DECIDED = 0`
- `OUTCOME_ABSTAIN_CONF = 1`
- `OUTCOME_ABSTAIN_MARGIN = 2`
- `OUTCOME_FALLBACK_ERR = 3`
- `MAX_CHOICES = 32`
- `BPS_SCALE = 10000`
- `LOGPROB_INVALID = -1000000000`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/math` (allow: `pure`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `ChoiceTable`: `0 <= count and count <= 32 and len(meta) >= 288 and 0 <= str_arena.count and str_arena.count <= len(str_arena.data)`
- `GatePolicy`: `0 <= min_conf_bps and min_conf_bps <= 10000 and 0 <= min_margin_bps and min_margin_bps <= 10000`
- `ScoreResult`: `0 <= count and count <= 32 and len(scores_bps) >= 32`
- `GateVerdict`: `0 <= outcome and outcome <= 3 and -1 <= choice_idx and choice_idx < 32 and 0 <= top_bps and top_bps <= 10000 and 0 <= second_bps and second_bps <= 10000 and 0 <= margin_bps and margin_bps <= 10000`

## Behavior

### `outcome_name(outcome: int) -> bytes`
Maps a `GateVerdict.outcome` constant (`0..=3`) to a stable Prometheus/JSON label (`"decided"`, `"abstain_conf"`, `"abstain_margin"`, `"fallback_err"`).
- Returns `len(result) >= 7`

| outcome | returns |
| --- | --- |
| 0 | "decided" |
| 1 | "abstain_conf" |
| 2 | "abstain_margin" |
| 3 | "fallback_err" |
| 99 | "fallback_err" |

### `gate_policy_new(min_conf_bps: int, min_margin_bps: int, fallback_dest: bytes, fallback_sink: bytes) -> GatePolicy`
Constructs a bounded `GatePolicy`, clamping `min_conf_bps` and `min_margin_bps` into `[0, 10000]`.
- Returns `0 <= result.min_conf_bps <= 10000 and 0 <= result.min_margin_bps <= 10000`

### `choice_table_new() -> ChoiceTable`
Creates an empty closed-world `ChoiceTable` (capacity `32` choices).
- Returns `result.count == 0`

### `choice_table_add(tbl: ChoiceTable, id: bytes, description: bytes, min_conf_bps: int, dest_node: bytes, sink_id: bytes) -> int`
Appends a choice with per-choice confidence floor `min_conf_bps` (clamped to `[0, 10000]`) and target route `(dest_node, sink_id)`. Rejects empty or duplicate `id` or full tables (`-1`).
- Returns `-1 <= result < 32 and ((len(id) == 0 or old(tbl.count) >= 32) implies result == -1) and (result >= 0 implies tbl.count == old(tbl.count) + 1)`

### `choice_table_count(tbl: ChoiceTable) -> int`
Returns the number of registered choices (`0..=32`).
- Returns `result == tbl.count`

### `choice_table_id(tbl: ChoiceTable, idx: int) -> bytes`
Returns the `id` bytes of choice `idx`, or `""` if out of bounds.
- Returns `(idx < 0 or idx >= tbl.count) implies len(result) == 0`
- Unchecked: `reads choice ID slice from str_arena; covered by ext/decision unit tests`

### `choice_table_desc(tbl: ChoiceTable, idx: int) -> bytes`
Returns the human description bytes of choice `idx`, or `""` if out of bounds.
- Returns `(idx < 0 or idx >= tbl.count) implies len(result) == 0`
- Unchecked: `reads choice description slice from str_arena; covered by ext/decision unit tests`

### `choice_table_min_conf(tbl: ChoiceTable, idx: int) -> int`
Returns the per-choice minimum confidence floor in basis points (`0..=10000`), or `0` if out of bounds.
- Returns `0 <= result <= 10000 and ((idx < 0 or idx >= tbl.count) implies result == 0)`
- Unchecked: `reads per-choice confidence slot from meta buf; covered by ext/decision unit tests`

### `choice_table_dest(tbl: ChoiceTable, idx: int) -> bytes`
Returns the target destination node bytes for choice `idx`, or `""` if out of bounds.
- Returns `(idx < 0 or idx >= tbl.count) implies len(result) == 0`
- Unchecked: `reads choice destination slice from str_arena; covered by ext/decision unit tests`

### `choice_table_sink(tbl: ChoiceTable, idx: int) -> bytes`
Returns the target sink ID bytes for choice `idx`, or `""` if out of bounds.
- Returns `(idx < 0 or idx >= tbl.count) implies len(result) == 0`
- Unchecked: `reads choice sink slice from str_arena; covered by ext/decision unit tests`

### `choice_table_find_id(tbl: ChoiceTable, id: bytes) -> int`
Looks up `id` in `tbl` and returns its index (`0..count-1`), or `-1` if absent.
- Returns `-1 <= result < 32 and ((len(id) == 0 or tbl.count == 0) implies result == -1)`
- Unchecked: `linear scan over arena-backed choice IDs; covered by ext/decision unit tests`

### `score_request_new(question: bytes, input_text: bytes, choices: ChoiceTable, context_kv: bytes) -> ScoreRequest`
Packages an unstructured classification request against a closed `ChoiceTable`.
- Returns `result.choices.count == choices.count`

### `score_result_ok(count: int, scores_bps: buf, latency_ms: int, model_id: bytes) -> ScoreResult`
Wraps a validated `count`-element (`1..=32`) basis-point score buffer into an `ok == true` `ScoreResult`. Copies `scores_bps[0..count]` into a 32-word result buffer, rejecting any score outside `[0, 10000]` by returning `ok == false`.
- Returns `0 <= result.count <= 32`

### `score_result_err(latency_ms: int, err_msg: bytes) -> ScoreResult`
Constructs an error `ScoreResult` (`ok == false`).
- Returns `not result.ok and result.count == 0`

### `evaluate_gate(choices: ChoiceTable, res: ScoreResult, policy: GatePolicy) -> GateVerdict`
Evaluates a closed-world decision gate over `res` and `choices` under `policy`. Proves in Z3 that `OUTCOME_DECIDED` is returned only when `res.ok`, `choices.count > 0`, `0 <= choice_idx < choices.count`, `top_bps >= max(policy.min_conf_bps, choice_min_conf)`, and `top_bps - second_bps >= policy.min_margin_bps`. Otherwise routes deterministically to `(policy.fallback_dest, policy.fallback_sink)` with `choice_idx == -1`.
- Returns `0 <= result.outcome <= 3 and ((not res.ok or choices.count <= 0) implies result.outcome == 3) and ((result.outcome == 0) implies (res.ok and 0 <= result.choice_idx and result.choice_idx < choices.count and result.top_bps >= policy.min_conf_bps and result.margin_bps >= policy.min_margin_bps)) and ((result.outcome != 0) implies result.choice_idx == -1)`

### `parse_prob_bps(raw: bytes) -> int`
Parses a JSON decimal probability (`"0"`, `"1"`, `"0.935"`, `"9.2e-1"`, `"1.5e-2"`) into exact integer basis points `0..=10000`, or `-1` if malformed, negative, or `> 1.0`.
- Returns `-1 <= result <= 10000`

| raw | returns |
| --- | --- |
| "0" | 0 |
| "1" | 10000 |
| "1.0000" | 10000 |
| "0.935" | 9350 |
| "0.05" | 500 |
| "0.12345" | 1235 |
| "9.2e-1" | 9200 |
| "1.5e-2" | 150 |
| "-0.1" | -1 |
| "1.01" | -1 |
| "nan" | -1 |
| "" | -1 |

### `parse_logprob_milli(raw: bytes) -> int`
Parses a JSON log-probability decimal (`"-0.082"`, `"0"`, `"-2.6"`, `"-12.345"`) into clamped milli-nats `[-1000000, 1000000]`, or `LOGPROB_INVALID` (`-1000000000`) if malformed.

| raw | returns |
| --- | --- |
| "0" | 0 |
| "-0.082" | -82 |
| "-2.6" | -2600 |
| "0.0" | 0 |
| "-1.5e-1" | -150 |
| "abc" | -1000000000 |
| "" | -1000000000 |

### `softmax_logprobs_to_bps(logprobs_milli: buf, present: buf, count: int) -> buf`
Converts `count` (`1..=32`) optional milli-nat log-probabilities (`present[i] != 0` marks observed choice tokens) via numerically stable `exp((x - max_x) / 1000.0)` softmax into a 32-word buffer of calibrated basis points (`0..=10000`).
- Given `0 <= count <= 32 and len(logprobs_milli) >= 32 and len(present) >= 32`
- Returns `len(result) >= 32`

### `choice_label_letter(idx: int) -> bytes`
Returns the canonical single-character choice token (`"A"`..`"Z"` for `0..=25`, `"0"`..`"5"` for `26..=31`, or `""` out of range) for OpenAI-compatible 1-token logprobs classification.

| idx | returns |
| --- | --- |
| 0 | "A" |
| 1 | "B" |
| 25 | "Z" |
| 26 | "0" |
| 31 | "5" |
| 32 | "" |

### `choice_index_from_token(choices: ChoiceTable, tok: bytes) -> int`
Matches a model output token (trimmed of leading/trailing ASCII whitespace/quotes/punctuation) against canonical single-letter choice labels (`A`..`Z`, `0`..`5`) or exact choice IDs, returning `0..choices.count-1` or `-1`.
- Returns `-1 <= result < 32 and ((len(tok) == 0 or choices.count == 0) implies result == -1)`
- Unchecked: `matches model token against arena-backed choice labels; covered by ext/decision unit tests`

### `verdict_to_json(v: GateVerdict, model_id: bytes, latency_ms: int) -> bytes`
Serializes a `GateVerdict` into a compact RFC 8259 JSON audit payload.
- Returns `len(result) >= 2`

### `mock_scorer_fixed(scores_bps: buf, count: int, model_id: bytes) -> ScorerFn`
Returns a deterministic offline `ScorerFn` always returning the supplied `scores_bps[0..count]`.
- Unchecked: `returns higher-order ScorerFn closure; covered by ext/decision unit tests`

### `mock_scorer_by_keyword(keyword: bytes, match_idx: int, match_bps: int, default_idx: int, default_bps: int) -> ScorerFn`
Returns a deterministic offline `ScorerFn` assigning `match_bps` to `match_idx` when `input_text` contains `keyword`, or `default_bps` to `default_idx` otherwise (distributing remaining probability mass to another slot).
- Unchecked: `returns higher-order ScorerFn closure; covered by ext/decision unit tests`
