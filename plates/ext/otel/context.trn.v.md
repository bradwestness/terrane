# ext/otel/context

Pure-allocation (`Only: alloc`), Z3-verified W3C Trace Context (`traceparent`) parser, validator,
propagator, and browser `Server-Timing` header formatter.

## Constants
- `TRACE_FLAG_NONE = 0`
- `TRACE_FLAG_SAMPLED = 1`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` W3C `traceparent` and `Server-Timing` codec — safe to import in pure business-logic modules without granting `clock` or `net`.

## Behavior

### `trace_ctx_empty() -> TraceCtx`

Returns an invalid empty `TraceCtx` (`valid = false`).

### `trace_ctx_new(trace_hi: int, trace_lo: int, span_id: int, parent_span_id: int, flags: int) -> TraceCtx`

Constructs a `TraceCtx`, setting `valid = true` iff `(trace_hi != 0 or trace_lo != 0)` and
`span_id != 0`. Flags are masked to 8 bits (`flags & 255`).

### `trace_ctx_child(parent: TraceCtx, new_span_id: int) -> TraceCtx`

Derives a child `TraceCtx` preserving `parent`'s 128-bit trace ID and flags, setting
`parent_span_id = parent.span_id` and `span_id = new_span_id`.

### `is_sampled(ctx: TraceCtx) -> bool`

Returns `true` iff `ctx.valid` and the W3C sampled flag (`bit 0`) is set.

### `format_hex64(v: int) -> bytes`

Formats a 64-bit integer `v` as exactly 16 lowercase hexadecimal ASCII characters.

- Returns `len(result) == 16`

| v | returns |
| --- | --- |
| 0 | "0000000000000000" |
| 255 | "00000000000000ff" |
| 305419896 | "0000000012345678" |

### `format_trace_id(ctx: TraceCtx) -> bytes`

Formats `ctx`'s 128-bit trace ID (`trace_hi || trace_lo`) as exactly 32 lowercase hex characters.

- Returns `len(result) == 32`

### `format_span_id(ctx: TraceCtx) -> bytes`

Formats `ctx.span_id` as exactly 16 lowercase hex characters.

- Returns `len(result) == 16`

### `format_traceparent(ctx: TraceCtx) -> bytes`

Formats a valid `TraceCtx` as a W3C `traceparent` header value (`00-<32hex>-<16hex>-<2hex>`,
55 bytes), or empty bytes when `ctx.valid` is `false`.

- Returns `len(result) == 0 or len(result) == 55`

### `parse_traceparent(hdr: bytes) -> TraceCtx`

Strictly parses a W3C `traceparent` header (`00-<32-hex-trace-id>-<16-hex-span-id>-<2-hex-flags>`,
trimming surrounding ASCII whitespace). Rejects invalid versions, non-hex characters, uppercase
malformed lengths, or all-zero trace/span IDs by returning `valid = false`.

### `extract_traceparent_from_headers(req_headers: bytes) -> TraceCtx`

Scans newline-delimited `Name: Value` HTTP request headers case-insensitively for `traceparent`
and parses its value via `parse_traceparent`. Returns `valid = false` if absent or malformed.

### `format_server_timing(metric_name: bytes, dur_ns: int) -> bytes`

Formats a W3C `Server-Timing` entry `<metric_name>;dur=<ms>.<hundredths>` from a nanosecond
duration `dur_ns` (clamping negative durations to `0`).

- Returns `len(result) >= 6`

| metric_name | dur_ns | returns |
| --- | --- | --- |
| "app" | 1250000 | "app;dur=1.25" |
| "db" | 50000 | "db;dur=0.05" |
| "view" | 0 | "view;dur=0.00" |
