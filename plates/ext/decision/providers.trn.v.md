# ext/decision/providers

Vendor-agnostic HTTP decision-model adapters, wire codecs, hardware-atomic circuit breaker, and
thread-safe in-memory score cache decorators implementing `ext/decision/core::ScorerFn`. Supports:
1. **Dedicated Calibrated-Choice HTTP APIs** (e.g., Foundry `Microsoft-Decision-1.1`, custom ONNX/Triton classifiers) via `calibrated_http_scorer`.
2. **OpenAI-Compatible Logprobs Classifiers** (Ollama, vLLM, llama.cpp, OpenRouter, Azure OpenAI, OpenAI) via `openai_logprobs_scorer` with automatic `softmax` calibration into `0..=10000` bps.
3. **Composable Thread-Safe Decorators** (`scorer_with_breaker`, `scorer_with_shared_cache`, `scorer_with_cache`) safe for concurrent `WeirHost` worker threads.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `ext/http` (allow: `alloc, clock, fs, net, rng`)
- `ext/resilience` (allow: `alloc, clock, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 8 MB
- Fuel: <= 20,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Invariants
- `ScoreCache`: `len(lock_stats) >= 4 and len(slots) >= 2304 and 100 <= ttl_ms and ttl_ms <= 86400000`

## Behavior

### `build_calibrated_request_json(req: ext/decision/core::ScoreRequest, model: bytes) -> bytes`
Builds an RFC 8259 JSON request payload (`model`, `question`, `input`, `choices`) for dedicated calibrated decision-model HTTP endpoints.
- Returns `len(result) >= 2`

### `parse_calibrated_response_json(body: bytes, choices: ext/decision/core::ChoiceTable, latency_ms: int, model_fallback: bytes) -> ext/decision/core::ScoreResult`
Parses either `{"choices":[{"id":"...","probability":0.93},...]}` (also accepting `"score"`) or `{"scores":{"id":0.93,...}}` into a validated `ScoreResult` (`0..=10000` bps), returning `ok == false` on malformed JSON or out-of-range scores.
- Returns `0 <= result.count <= 32`

### `build_openai_logprobs_request_json(req: ext/decision/core::ScoreRequest, model: bytes) -> bytes`
Builds an OpenAI-compatible `/v1/chat/completions` JSON payload (`max_tokens: 1`, `temperature: 0`, `logprobs: true`, `top_logprobs`) mapping `req.choices` to single-character labels (`A`..`Z`, `0`..`5`).
- Returns `len(result) >= 2`

### `parse_openai_logprobs_response_json(body: bytes, choices: ext/decision/core::ChoiceTable, latency_ms: int, model_fallback: bytes) -> ext/decision/core::ScoreResult`
Extracts `choices[0].logprobs.content[0].top_logprobs`, converts observed choice tokens via numerically stable `softmax_logprobs_to_bps` into `0..=10000` bps, and falls back to `choices[0].message.content` when logprobs are omitted by local servers.
- Returns `0 <= result.count <= 32`

### `calibrated_http_scorer(endpoint_url: bytes, auth_header_name: bytes, auth_header_val: bytes, model: bytes, timeout_ms: int) -> ext/decision/core::ScorerFn`
Creates a `ScorerFn` posting to a calibrated-choice HTTP/HTTPS endpoint with optional custom auth header (e.g., `"Authorization"` + `"Bearer ..."` or `"api-key"` + `"..."`).
- Unchecked: `performs live HTTP/HTTPS POST via ext/http/client; covered by live E2E tests`

### `openai_logprobs_scorer(base_url: bytes, api_key: bytes, model: bytes, timeout_ms: int) -> ext/decision/core::ScorerFn`
Creates a `ScorerFn` posting to an OpenAI-compatible chat completions endpoint (Ollama, vLLM, llama.cpp, OpenRouter, Azure OpenAI, OpenAI) and calibrating token logprobs into basis points.
- Unchecked: `performs live HTTP/HTTPS POST via ext/http/client; covered by live E2E tests`

### `scorer_with_breaker(inner: ext/decision/core::ScorerFn, threshold: int, cooldown_ms: int) -> ext/decision/core::ScorerFn`
Wraps any `ScorerFn` with a thread-safe hardware-atomic `CircuitBreaker` (`CLOSED -> OPEN -> HALF_OPEN`), failing fast during model outages without stalling sibling workers.
- Unchecked: `returns higher-order ScorerFn with atomic breaker state; covered by live E2E tests`

### `score_cache_new(ttl_ms: int) -> ScoreCache`
Creates a 64-slot thread-safe hardware-atomic in-memory decision score cache with TTL clamped to `[100, 86400000]` ms.
- Returns `100 <= result.ttl_ms <= 86400000`

### `score_cache_hits(cache: ScoreCache) -> int`
Returns the atomic cumulative cache hit count (`>= 0`).
- Returns `result >= 0`
- Unchecked: `reads hardware-atomic hit counter from lock_stats buf; covered by live E2E tests`

### `score_cache_misses(cache: ScoreCache) -> int`
Returns the atomic cumulative cache miss count (`>= 0`).
- Returns `result >= 0`
- Unchecked: `reads hardware-atomic miss counter from lock_stats buf; covered by live E2E tests`

### `scorer_with_shared_cache(inner: ext/decision/core::ScorerFn, cache: ScoreCache) -> ext/decision/core::ScorerFn`
Wraps `inner` with an inspectable thread-safe `ScoreCache`, deduplicating identical `(question, input, choices)` requests with zero heap allocations on hit.
- Unchecked: `returns higher-order ScorerFn sharing atomic ScoreCache; covered by live E2E tests`

### `scorer_with_cache(inner: ext/decision/core::ScorerFn, ttl_ms: int) -> ext/decision/core::ScorerFn`
Convenience wrapper creating a dedicated `ScoreCache` of `ttl_ms` and returning `scorer_with_shared_cache(inner, cache)`.
- Unchecked: `returns higher-order ScorerFn with private atomic ScoreCache; covered by live E2E tests`
