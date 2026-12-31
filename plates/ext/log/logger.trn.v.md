# ext/log/logger

Level-filtered structured `Logger` with pluggable sink bitmasks (`PrettyTty`, `JsonStdout`,
`JsonStderr`, `Memory`, `OtlpHttp`, `Auto`), `LOG_LEVEL`/`LOG_FORMAT` environment configuration,
pure-`alloc` `LogBuf` flushing, and OTLP/HTTP batch export via `ext/otel`.

## Constants
- `SINK_NONE = 0`
- `SINK_PRETTY_STDOUT = 1`
- `SINK_JSON_STDOUT = 2`
- `SINK_JSON_STDERR = 4`
- `SINK_MEMORY = 8`
- `SINK_OTLP = 16`
- `SINK_AUTO = 32`

## Permissions
- Only: `alloc, async, clock, fs, http, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `std/time` (allow: `clock`)
- `std/io` (allow: `alloc, io`)
- `ext/otel` (allow: `alloc, async, clock, fs, http, io, net, rng`)

## Limits
- Wasm size: <= 320 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Guidance
- Initialize once via `logger_from_env(service, target)` outside `(arena_scope ...)` and optionally attach OTLP via `logger_with_otlp`; pass active `TraceCtx` and `req_id` to `logger_emit` for correlated JSON logs. Pure modules can buffer logs with `ext/log/record::LogBuf` and flush at the edge.

## Behavior

### `logger_new(min_level: int, sink_mask: int, service_name: bytes, target: bytes) -> Logger`

Constructs a `Logger` with minimum severity `min_level` and active sinks `sink_mask`. When
`SINK_AUTO` (`32`) is set, probes `std/io/term::use_color(1)` to select `SINK_PRETTY_STDOUT` on an
interactive TTY or `SINK_JSON_STDOUT` when piped/redirected.

### `logger_from_env(service_name: bytes, target: bytes) -> Logger`

Builds a `Logger` configured from `LOG_LEVEL`, `LOG_FORMAT` (`"pretty"`, `"json"`, `"auto"`), and
`OTEL_EXPORTER_OTLP_ENDPOINT` (automatically enabling `SINK_OTLP` when an OTLP endpoint is set).

### `logger_set_level(l: Logger, min_level: int) -> unit`

Updates the runtime minimum severity filter of `l`.

### `logger_with_otlp(l: Logger, cfg: ext/otel/export::OtlpConfig) -> unit`

Attaches an explicit `OtlpConfig` to `l` and enables `SINK_OTLP` when `cfg.endpoint` is non-empty.

### `logger_emit(l: Logger, level: int, target_override: bytes, msg: bytes, fields_json: bytes, trace: ext/otel/context::TraceCtx, req_id: bytes) -> bool`

Filters `level >= l.min_level`, stamps `std/time/clock::now_ns()`, and dispatches the log event to
every active sink in `l.sink_mask`. Returns `true` if emitted or `false` if filtered out.

### `logger_debug(l: Logger, msg: bytes) -> bool`

Emits a `LVL_DEBUG` log entry on `l`.

### `logger_info(l: Logger, msg: bytes) -> bool`

Emits a `LVL_INFO` log entry on `l`.

### `logger_warn(l: Logger, msg: bytes) -> bool`

Emits a `LVL_WARN` log entry on `l`.

### `logger_error(l: Logger, msg: bytes) -> bool`

Emits a `LVL_ERROR` log entry on `l`.

### `logger_flush_buf(l: Logger, b: ext/log/record::LogBuf, trace: ext/otel/context::TraceCtx, req_id: bytes) -> int`

Replays every record accumulated in pure-`alloc` `LogBuf` `b` through `l`'s active sinks tagged with
`trace` and `req_id`, clears `b`, and returns the count of emitted entries.

- Returns `result >= 0`

### `logger_flush_otlp(l: Logger) -> bool`

Wraps buffered OTLP `LogRecord` JSON entries via `ext/otel/otlp::encode_logs_json` and POSTs them
to `<endpoint>/v1/logs` via `ext/otel/export::export_logs_json_http`, clearing the buffer on success.

### `logger_memory_output(l: Logger) -> bytes`

Returns all structured JSON lines captured by `SINK_MEMORY` (ideal for deterministic unit tests).

### `logger_emitted_count(l: Logger) -> int`

Returns the total number of log entries emitted by `l`.

- Returns `result >= 0`

### `logger_dropped_count(l: Logger) -> int`

Returns the total number of log entries filtered below `l.min_level`.

- Returns `result >= 0`

### `logger_emit_scoped(l: Logger, level: int, target_override: bytes, msg: bytes, extra_fields_json: bytes, scope: ext/log/sampler::ScopedFields) -> bool`

Emits a log entry merging `scope`'s persistent structured fields, W3C `TraceCtx`, and `req_id`
with optional per-call `extra_fields_json`.

- Unchecked: `dispatches scoped log entry through Logger sinks`

### `logger_info_scoped(l: Logger, msg: bytes, scope: ext/log/sampler::ScopedFields) -> bool`

Emits a `LVL_INFO` entry carrying all bound fields, trace context, and request ID in `scope`.

- Unchecked: `dispatches scoped INFO log entry through Logger sinks`

### `logger_warn_scoped(l: Logger, msg: bytes, scope: ext/log/sampler::ScopedFields) -> bool`

Emits a `LVL_WARN` entry carrying all bound fields, trace context, and request ID in `scope`.

- Unchecked: `dispatches scoped WARN log entry through Logger sinks`

### `logger_error_scoped(l: Logger, msg: bytes, scope: ext/log/sampler::ScopedFields) -> bool`

Emits a `LVL_ERROR` entry carrying all bound fields, trace context, and request ID in `scope`.

- Unchecked: `dispatches scoped ERROR log entry through Logger sinks`

### `logger_error_sampled(l: Logger, sampler: ext/log/sampler::LogSampler, err_key: bytes, now_ms: int, msg: bytes, scope: ext/log/sampler::ScopedFields) -> bool`

Rate-limits duplicate error emissions keyed by `err_key` via `sampler`: returns `false` when
suppressed, or emits a `LVL_ERROR` entry through `l` (automatically attaching `"suppressed_count"`
when duplicates were suppressed since the previous emission).

- Unchecked: `checks LogSampler and dispatches sampled ERROR log entry`
