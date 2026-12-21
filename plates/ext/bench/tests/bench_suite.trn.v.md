# ext/bench/tests/bench_suite

Unit tests for `ext/bench/stats` (histogram quantiles, throughput & latency math, JSON/Markdown
formatters) and `ext/bench/http::count_http_responses` (pipelined HTTP/1.1 response framing).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `ext/bench` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Fuel: <= 500,000

## Tests

### `test_histogram_quantiles_and_formatting() -> bool`

Records latency samples across buckets and verifies `p50`/`p95`/`p99`, `ops_per_sec`, `ns_per_op`,
`summarize_hist`, JSON output, and Markdown row formatting.

### `test_count_http_responses_framing() -> bool`

Verifies `count_http_responses` on single, pipelined multi-response, partial trailing, and non-200
HTTP/1.1 byte streams.
