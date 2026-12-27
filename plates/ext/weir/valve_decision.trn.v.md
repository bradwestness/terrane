# ext/weir/valve_decision

Pluggable probabilistic **Decision Model Valve** and **Rules-First Hybrid Valve** for `ext/weir/host`.
Adapts any vendor-agnostic `ext/decision/core::ScorerFn` (dedicated calibrated decision APIs,
OpenAI-compatible logprobs classifiers like Ollama/vLLM/OpenRouter, cached/breaker-guarded
decorators, or deterministic offline mocks) into a `WeirHost` `ValveRouterFn` with:
- Exact fixed-point basis-point (`0..=10000` bps) confidence & top-2 margin gating
- Deterministic fallback routing (`human_review` / `dlq`) on abstention or model outage
- Rules-first hybrid composition (`hybrid_valve_router`) so deterministic `ext/rules` / `ext/cel`
  guardrails execute in microseconds with zero model calls before falling through to the scorer
- Thread-safe hardware-atomic Prometheus telemetry (`weir_decision_total`,
  `weir_decision_rules_shortcircuit_total`, `weir_decision_latency_ms_total`)

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/decision` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `DecisionValveMetrics`: `len(counters) >= 8`

## Behavior

### `decision_valve_metrics_new() -> DecisionValveMetrics`
Allocates a zero-initialized, thread-safe hardware-atomic counter block for a decision valve.
- Returns `len(result.counters) >= 8`

### `decision_valve_count(m: DecisionValveMetrics, outcome: int) -> int`
Returns the atomic counter for a decision outcome (`0`=decided, `1`=abstain_conf, `2`=abstain_margin, `3`=fallback_err, `4`=rules_shortcircuit), or `0` for invalid indices.
- Returns `result >= 0`
- Unchecked: `reads hardware-atomic counter slot; covered by ext/weir unit & E2E tests`

### `decision_valve_rules_shortcircuits(m: DecisionValveMetrics) -> int`
Returns the atomic count of envelopes resolved directly by deterministic rules without invoking the decision model.
- Returns `result >= 0`
- Unchecked: `reads hardware-atomic counter slot; covered by ext/weir unit & E2E tests`

### `decision_valve_prometheus_text(m: DecisionValveMetrics, valve_name: bytes) -> bytes`
Renders Prometheus text-exposition metrics (`weir_decision_total`, `weir_decision_rules_shortcircuit_total`, `weir_decision_latency_ms_total`, `weir_decision_last_confidence_bps`, `weir_decision_last_margin_bps`) ready to append to `/metrics`.
- Returns `len(result) >= 32`

### `default_envelope_prompt() -> PromptBuilderFn`
Returns a default `PromptBuilderFn` that formats `SignalEnvelope` (`signal_id`, `channel`, `key`, `payload_json`) into a concise text prompt for classification.
- Unchecked: `returns higher-order PromptBuilderFn closure; covered by ext/weir unit tests`

### `rules_undecided() -> ext/weir/envelope::RouteResult`
Returns a sentinel `RouteResult` with empty `dest_node`, signaling `hybrid_valve_router` to delegate the envelope to the probabilistic decision valve.
- Returns `len(result.dest_node) == 0 and not result.to_dlq`

### `decision_valve_eval(valve_node: bytes, dlq_node: bytes, question: bytes, choices: ext/decision/core::ChoiceTable, policy: ext/decision/core::GatePolicy, scorer: ext/decision/core::ScorerFn, prompt_fn: PromptBuilderFn, metrics: DecisionValveMetrics, ev: ext/weir/envelope::SignalEnvelope) -> ext/weir/envelope::RouteResult`
Evaluates a single `SignalEnvelope` through `prompt_fn` -> `scorer` -> `evaluate_gate`, updates atomic `metrics`, attaches `x-weir-decision-*` audit headers, and returns the routed `RouteResult` (never invoking unverified destinations).
- Returns `0 <= result.amount <= 1000000000`

### `decision_valve_router(valve_node: bytes, dlq_node: bytes, question: bytes, choices: ext/decision/core::ChoiceTable, policy: ext/decision/core::GatePolicy, scorer: ext/decision/core::ScorerFn, prompt_fn: PromptBuilderFn, metrics: DecisionValveMetrics) -> ext/weir/envelope::ValveRouterFn`
Constructs a pluggable `ext/weir/envelope::ValveRouterFn` backed by `decision_valve_eval`, ready to pass directly into `ext/weir/host::weir_host_new`.
- Unchecked: `returns higher-order ValveRouterFn closure; covered by ext/weir unit & E2E tests`

### `hybrid_valve_router(fast_rules: RulesGateFn, fallback_decision: ext/weir/envelope::ValveRouterFn, metrics: DecisionValveMetrics) -> ext/weir/envelope::ValveRouterFn`
Composes a deterministic rules-first gate (`fast_rules`) in front of `fallback_decision`: if `fast_rules(ev)` returns a non-empty `dest_node`, it short-circuits with zero model calls and increments `rules_shortcircuit`; otherwise it delegates to `fallback_decision(ev)`.
- Unchecked: `returns higher-order ValveRouterFn closure; covered by ext/weir unit & E2E tests`
