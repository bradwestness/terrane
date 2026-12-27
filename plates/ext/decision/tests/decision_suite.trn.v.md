# ext/decision/tests/decision_suite

Native unit tests for `ext/decision/core` and `ext/decision/providers` wire codecs: closed-world
confidence/margin gating, per-choice stricter floors, malformed score rejection, numerically stable
softmax logprobs calibration, token matching, calibrated & OpenAI JSON codecs, and audit JSON.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/json` (allow: `alloc`)
- `ext/decision` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Tests

### `test_gate_confidence_and_per_choice_floors() -> bool`
Verifies `evaluate_gate` autonomous routing, per-choice stricter confidence thresholds, and abstention fallback.

### `test_gate_margin_abstention_and_error_fallback() -> bool`
Verifies top-2 margin abstention (`OUTCOME_ABSTAIN_MARGIN`), provider errors (`OUTCOME_FALLBACK_ERR`), and out-of-range score rejection.

### `test_softmax_tokens_and_wire_codecs() -> bool`
Verifies `softmax_logprobs_to_bps`, `choice_index_from_token`, `parse_calibrated_response_json` (array & map formats), `parse_openai_logprobs_response_json` (logprobs & message fallback), and `verdict_to_json`.
