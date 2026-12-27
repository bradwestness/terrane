# ext/decision

Vendor-agnostic, Z3-verified probabilistic **Decision Model** classification, confidence/margin
gating, and pluggable scorer providers (`ScorerFn`). Wraps untrusted probabilistic scoring models
(dedicated calibrated decision APIs, OpenAI-compatible logprobs servers such as Ollama/vLLM/llama.cpp/
OpenRouter/Azure, or deterministic offline mocks) behind an exact fixed-point (`0..=10000` bps)
closed-world policy gate with per-choice confidence floors, top-2 margin abstention, thread-safe
circuit-breaker fail-safe, and atomic in-memory score caching.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/math` (allow: `pure`)
- `std/time` (allow: `clock`)
- `ext/http` (allow: `alloc, clock, fs, net, rng`)
- `ext/resilience` (allow: `alloc, clock, rng`)

## Limits
- Wasm size: <= 352 KB
- Memory: <= 16 MB
- Fuel: <= 100,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked
