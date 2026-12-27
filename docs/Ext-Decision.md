# Probabilistic Decision Models & Weir Decision Valves (`ext/decision`, `ext/weir/valve_decision`)

`ext/decision` provides a **vendor-agnostic, Z3-verified probabilistic classification and routing gate** for Terrane services—and `ext/weir/valve_decision` plugs it directly into `ext/weir/host` as a `ValveRouterFn` (standalone or rules-first hybrid).

Unlike open-ended generative LLM calls, a decision model scores unstructured input (emails, support tickets, webhooks, logs) against a **closed, finite set of choices** (`ChoiceTable`, up to `32` options) and returns calibrated probabilities. Terrane isolates the untrusted model behind a pure (`Only: alloc`) Z3-verified fixed-point gate (`0..=10000` basis points):

- **Closed-world routing:** the model can never invent routes or skip invariants; `evaluate_gate` proves `choice_idx` is strictly within `0..choices.count-1` whenever `outcome == OUTCOME_DECIDED`.
- **Per-choice confidence floors & top-2 margin abstention:** set a global floor (e.g. `8000` bps = `80%`) plus stricter per-choice floors (e.g. `auto_refund` requires `9500` bps) and a minimum gap between the #1 and #2 choices (`min_margin_bps = 1500` = `15%`). Ambiguous or low-confidence inputs deterministically route to `policy.fallback_dest` / `policy.fallback_sink` (such as a `human_review` stock backed by `ext/jobs`).
- **Fail-safe under model outages:** `scorer_with_breaker` wraps any `ScorerFn` with a thread-safe hardware-atomic circuit breaker so timeouts or 5xx storms fail fast to `OUTCOME_FALLBACK_ERR` -> `human_review` while `/healthz` stays `200 OK` and sibling workers keep running.
- **Zero-allocation atomic score caching:** `scorer_with_shared_cache` / `scorer_with_cache` deduplicates identical `(question, input, choices)` requests across OS threads with zero duplicate HTTP calls.

## Modules

| Module | Capabilities | Purpose |
| --- | --- | --- |
| `ext/decision/core` | `Only: alloc` | `ChoiceTable`, `GatePolicy`, `ScoreRequest`, `ScoreResult`, `GateVerdict`, `ScorerFn`, Z3-verified `evaluate_gate`, fixed-point decimal/logprob parsers, `softmax_logprobs_to_bps`, audit JSON, and offline mock scorers. |
| `ext/decision/providers` | `alloc, async, clock, fs, io, net, rng` | `calibrated_http_scorer` (Foundry / ONNX / custom calibrated JSON APIs), `openai_logprobs_scorer` (Ollama, vLLM, llama.cpp, OpenRouter, Azure OpenAI, OpenAI with `softmax` logprob calibration), `scorer_with_breaker`, and `ScoreCache` / `scorer_with_shared_cache`. |
| `ext/weir/valve_decision` | `alloc, async, clock, fs, io, net, rng` | `decision_valve_router`, rules-first `hybrid_valve_router`, `default_envelope_prompt`, `DecisionValveMetrics`, and Prometheus exposition (`weir_decision_*`). |

## Plugging Into `WeirHost` (Rules-First Hybrid Valve)

```lisp
; 1. Declare closed choice table with per-choice confidence floors
(let_mut choices (call dc::choice_table_new))
(let _0 (call dc::choice_table_add choices "billing" "Invoices and charges" 8000 "auto_stock" "billing_sink"))
(let _1 (call dc::choice_table_add choices "auto_refund" "Instant refund" 9500 "auto_stock" "refund_sink"))
(let _2 (call dc::choice_table_add choices "support" "General tech support" 8000 "auto_stock" "support_sink"))

; 2. Configure policy + vendor-agnostic scorer (Foundry/ONNX OR local Ollama/vLLM/OpenRouter)
(let pol (call dc::gate_policy_new 8000 1500 "human_review" "review_sink"))
(let raw (call dp::openai_logprobs_scorer "http://127.0.0.1:11434" "" "qwen2.5:3b" 2000))
(let scorer (call dp::scorer_with_cache (call dp::scorer_with_breaker raw 3 15000) 60000))

; 3. Wrap with deterministic fast rules (microsecond latency, 0 model calls)
(let metrics (call vd::decision_valve_metrics_new))
(let dec_valve (call vd::decision_valve_router "triage_valve" "triage_dlq" "Classify ticket"
                 choices pol scorer (call vd::default_envelope_prompt) metrics))
(let router (call vd::hybrid_valve_router my_fast_rules dec_valve metrics))

; 4. Pass straight into WeirHost
(let h (call wh::weir_host_new "ticket-triage" graph router sink_dispatcher))
```
