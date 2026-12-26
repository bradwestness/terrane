# ext/otel/span

OpenTelemetry nanosecond spans, semantic attribute helpers, deterministic trace-ID ratio sampling,
and bounded `SpanBatch` collection (`ext/otel/span`).

## Constants
- `SPAN_KIND_INTERNAL = 1`
- `SPAN_KIND_SERVER = 2`
- `SPAN_KIND_CLIENT = 3`
- `SPAN_KIND_PRODUCER = 4`
- `SPAN_KIND_CONSUMER = 5`
- `SPAN_STATUS_UNSET = 0`
- `SPAN_STATUS_OK = 1`
- `SPAN_STATUS_ERROR = 2`

## Permissions
- Only: `alloc, clock, rng`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/rand` (allow: `rng`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 1 MB
- Fuel: <= 1,000,000
- Overflow: checked

## Invariants
- `Span`: `0 <= attrs_sb.count and attrs_sb.count <= len(attrs_sb.data)`
- `SpanBatch`: `0 <= spans_sb.count and spans_sb.count <= len(spans_sb.data)`

## Behavior

### `should_sample_ratio(trace_lo: int, basis_pts: int) -> bool`

Deterministically decides whether a trace with lower 64 bits `trace_lo` should be sampled at
`basis_pts` (`0` = 0%, `10000` = 100%).

| trace_lo | basis_pts | returns |
| --- | --- | --- |
| 42 | 0 | false |
| 42 | 10000 | true |

### `mint_trace_ctx(sampled: bool) -> ext/otel/context::TraceCtx`

Generates a fresh root `TraceCtx` with non-zero 128-bit `trace_id` and 64-bit `span_id` using
`std/rand/prng`.

### `mint_child_ctx(parent: ext/otel/context::TraceCtx) -> ext/otel/context::TraceCtx`

Derives a child `TraceCtx` with a freshly generated non-zero 64-bit `span_id`, or mints a new
root `TraceCtx` when `parent.valid` is `false`.

### `span_start_at(ctx: ext/otel/context::TraceCtx, name: bytes, kind: int, start_ns: int) -> Span`

Creates a new `Span` with an explicit nanosecond timestamp `start_ns` (pure `Only: alloc`,
deterministic for testing).

### `span_start(ctx: ext/otel/context::TraceCtx, name: bytes, kind: int) -> Span`

Starts a new `Span` stamped with `std/time/clock::now_ns()`.

### `span_attr_str(s: Span, key: bytes, val: bytes) -> unit`

Appends an OTLP string attribute (`{"key":...,"value":{"stringValue":...}}`) to `s`.

### `span_attr_i64(s: Span, key: bytes, val: int) -> unit`

Appends an OTLP integer attribute (`{"key":...,"value":{"intValue":"..."}}`) to `s`.

### `span_attr_bool(s: Span, key: bytes, val: bool) -> unit`

Appends an OTLP boolean attribute (`{"key":...,"value":{"boolValue":...}}`) to `s`.

### `span_set_ok(s: Span) -> unit`

Marks `s` with OTLP `STATUS_CODE_OK` (`1`).

### `span_set_error(s: Span, msg: bytes) -> unit`

Marks `s` with OTLP `STATUS_CODE_ERROR` (`2`) and error message `msg`.

### `span_end_at(s: Span, end_ns: int) -> int`

Records `s.end_ns = max(end_ns, s.start_ns)` and returns the non-negative duration in nanoseconds.

- Returns `result >= 0`

### `span_end(s: Span) -> int`

Records `s.end_ns = std/time/clock::now_ns()` and returns the non-negative duration in nanoseconds.

- Returns `result >= 0`

### `span_to_otlp_json(s: Span) -> bytes`

Serializes `s` to a single OTLP/HTTP JSON `Span` object.

- Returns `len(result) >= 2`

### `span_batch_new(service_name: bytes, max_spans: int) -> SpanBatch`

Allocates a bounded, arena-safe `SpanBatch` for `service_name` holding up to `clamp(max_spans, 1, 4096)`
spans in a fixed pre-allocated buffer (`8 KiB..=64 KiB`) so `span_batch_push` never reallocates
inside `ext/http/app`'s per-request `arena_scope`.

- Returns `0 <= result.spans_sb.count and result.spans_sb.count <= len(result.spans_sb.data)`

### `span_batch_push(b: SpanBatch, s: Span) -> bool`

Serializes and appends sampled span `s` into `b`'s pre-allocated buffer (never reallocating
`b.spans_sb.data`). Returns `false` (without incrementing `dropped`) if `s.ctx` is unsampled, or
increments `b.dropped` and returns `false` if `b` has reached `max_spans` or its fixed byte budget.

### `span_batch_clear(b: SpanBatch) -> unit`

Resets `b` (`count = 0`, `dropped = 0`, clears buffered JSON) for reuse after export.

### `span_batch_spans_json(b: SpanBatch) -> bytes`

Returns a byte slice containing the comma-separated serialized OTLP JSON span objects buffered in `b`.
