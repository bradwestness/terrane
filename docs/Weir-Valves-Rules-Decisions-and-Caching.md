# Weir Valves: Rules, Decision Models & Multi-Pod Caching

A Weir **Valve** sits between your incoming signals and your downstream buffers/sinks. It decides *where* each message goes, *how* it should be transformed, and *when* to shed or escalate it.

Weir supports three composable patterns that plug directly into `WeirHost`'s `ValveRouterFn`—and you can combine all three in the same valve:

1. **Deterministic Business Rules (`ext/rules` + `ext/cel`)** — microsecond latency, zero external calls, Z3-proved contracts for structured payloads and hard policy guardrails.
2. **Probabilistic Decision Models (`ext/decision` + `ext/weir/valve_decision`)** — vendor-agnostic classification for unstructured text (emails, support tickets, webhooks, logs) behind a Z3-verified confidence & margin gate.
3. **Multi-Pod L1/L2 Valve Caching (`ext/weir/cache` + `ext/cache`)** — FusionCache-style lookup caching with stampede protection and instant cross-pod cache busting when a Kubernetes pod receives an invalidation event.

---

## 1. Deterministic Rules Valves (`ext/rules` & `ext/cel`)

For structured payloads (JSON orders, payment events, telemetry records), Terrane recommends a **1-file-per-rule** layout under `rules/*.trn.v.md`:

- Each rule is a small, independently reviewable VerifiedMark spec (`Only: alloc`) with explicit Z3 contracts and example tables.
- **`ext/rules`** (`ruleset`, `session`) evaluates prioritized, deterministic rule sets with full match tracing so operators can see *which* rule routed an event.
- **`ext/cel`** lets you evaluate portable Common Expression Language predicates (`amount > 5000 && tier == 'vip' && !country.startsWith('SANCTION')`) that can be shared across HTTP auth policies, SQL `WHERE` compilation, and Weir routing valves. *(Not sure whether a rule belongs in a compile-time Z3 `.trn.v.md` contract or a runtime CEL expression? See the side-by-side guide in [[VerifiedMark Spec Format|Spec-Format]] and [[Auth, Identity & CEL Policies|Ext-Auth-and-CEL]].)*
- **Zero-cost fast path:** Because deterministic rules run purely in-process with zero network I/O, always run hard guardrails (blocklists, monetary caps, VIP overrides, schema rejections) *before* any database lookup or AI model call.

---

## 2. Probabilistic Decision Model Valves (`ext/decision` + `ext/weir/valve_decision`)

When an incoming email, support ticket, webhook, or alert is **unstructured**, deterministic rules alone are brittle—and full conversational LLMs are slow, expensive, and prone to inventing invalid categories.

**`ext/decision`** and **`ext/weir/valve_decision`** solve this cleanly without vendor lock-in:

### How the Z3-Verified Decision Gate Works

Instead of letting a model output free-form text or choose arbitrary routes, you declare a **closed `ChoiceTable`** (up to `32` choices) mapping each choice to its description, optional per-choice confidence floor, and Weir target `(dest_node, sink_id)`. The model only scores those choices, and `ext/decision/core::evaluate_gate` (`Only: alloc`, **336/336 Z3 proofs**) enforces the gate in exact integer basis points (`0..=10000` bps = `0.00%..100.00%`):

| Outcome | Condition | Routing Result |
| :--- | :--- | :--- |
| **`OUTCOME_DECIDED`** (`0`) | `res.ok`, `0 <= idx < count`, `top_bps >= max(policy.min_conf_bps, choice.min_conf_bps)`, and `top_bps - second_bps >= policy.min_margin_bps` | Routes autonomously to `(choice.dest_node, choice.sink_id)` with `x-weir-decision-*` audit headers. |
| **`OUTCOME_ABSTAIN_CONF`** (`1`) | Winning choice is below the global or per-choice confidence floor (e.g., `auto_refund` requires `95%`, model scored `91%`) | Routes deterministically to `(policy.fallback_dest, policy.fallback_sink)` (e.g., `human_review`). |
| **`OUTCOME_ABSTAIN_MARGIN`** (`2`) | Top two choices are too close (e.g., `52%` vs. `48%`, margin `400 < 1500` bps) | Routes deterministically to `human_review` instead of guessing. |
| **`OUTCOME_FALLBACK_ERR`** (`3`) | Model timeout, HTTP 5xx, open circuit breaker, or malformed/out-of-range scores | Fails safely to `human_review` / `dlq` while `/healthz` stays `200 OK`. |

### Vendor-Agnostic Providers (`ext/decision/providers`)

Any provider implementing `ScorerFn` plugs straight into `decision_valve_router`:

- **`calibrated_http_scorer(url, auth_header, auth_val, model, timeout_ms)`** — Speaks dedicated calibrated-choice JSON APIs (e.g., Microsoft Foundry `Microsoft-Decision-1.1`, Triton/ONNX classifiers, or custom services returning `{"choices":[{"id":"...","probability":0.93}]}` or `{"scores":{...}}`). Accepts any auth header (`api-key`, `Authorization: Bearer ...` from `ext/auth` Entra WLI/MI).
- **`openai_logprobs_scorer(base_url, api_key, model, timeout_ms)`** — Works with **Ollama, vLLM, llama.cpp, OpenRouter, Azure OpenAI, and OpenAI** by requesting 1-token classification (`max_tokens: 1, temperature: 0, logprobs: true, top_logprobs: K`) and calibrating observed choice logprobs via numerically stable `softmax` into `0..=10000` bps (with automatic `message.content` fallback for local servers that omit logprobs).
- **Composable thread-safe decorators:** Wrap any `ScorerFn` with `scorer_with_breaker(inner, threshold, cooldown_ms)` (hardware-atomic circuit breaker) and `scorer_with_shared_cache(inner, cache)` (64-slot zero-allocation atomic score cache deduplicating repeated payloads across OS threads).
- **Offline deterministic mocks:** `mock_scorer_fixed` and `mock_scorer_by_keyword` let you unit-test and simulate every abstention and fallback branch with zero network access.

### Rules-First Hybrid Valves (`hybrid_valve_router`)

In production, combine both layers with `hybrid_valve_router(fast_rules, decision_valve, metrics)`:

1. **`fast_rules(ev)`** runs first (e.g., `"refund > $500 -> mandatory human review"`, `"VIP customer -> priority queue"`). If it returns a non-empty `dest_node`, Weir routes immediately with **0 model calls** and increments `weir_decision_rules_shortcircuit_total`.
2. If `fast_rules(ev)` returns `vd::rules_undecided()`, Weir delegates to `decision_valve(ev)`, records `weir_decision_total{valve,outcome}` and `weir_decision_latency_ms_total`, and attaches `x-weir-decision-outcome`, `x-weir-decision-choice`, `x-weir-decision-confidence-bps`, and `x-weir-decision-margin-bps` to `out_headers_kv`.

See [[Decision Models Reference (`ext/decision`)|Ext-Decision]] for a full code walkthrough.

---

## 3. Multi-Pod Valve Caching & Cross-Pod Invalidation (`ext/weir/cache`)

When horizontally scaling a Weir consumer across multiple Kubernetes pods (for example, 8 pods consuming a Kafka topic or change feed), every message often needs reference data (customer tier, feature flags, pricing rules) from a database.

**`ext/weir/cache`** (built on [[`ext/cache`|Ext-Cache]]) solves both database load and stale-data races:

- **L1 + L2 + Stampede Protection:** In-process LRU L1 cache + pluggable L2 backing store (Redis/Valkey, Postgres, or custom) with single-flight stampede leases, jittered TTLs, and FusionCache-style Fail-Safe stale fallback during L2 blips.
- **Cross-Pod Cache Busting:** When Pod A processes an update event (e.g. `customer.tier_changed`), it calls `weir_cache_bust_key` or `weir_cache_bust_tag` to publish a lightweight invalidation envelope over your chosen backplane (NATS, Kafka, Redis pub/sub, or Postgres `LISTEN`/`NOTIFY`). Every sibling pod receives it via `weir_cache_receive_backplane` (with Z3-proved self-origin loop suppression) and evicts its local L1 copy immediately.
- **Unified Observability:** Merge `ext/cache/otel` hit/miss/failsafe/backplane metrics directly into Weir's `/metrics` endpoint alongside `weir_decision_*` and `weir_worker_*`.
