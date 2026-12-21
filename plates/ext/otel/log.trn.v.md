# ext/otel/log

Trace-correlated structured JSON log lines and OTLP `LogRecord` JSON formatters (`ext/otel/log`).

## Constants
- `SEV_DEBUG = 5`
- `SEV_INFO = 9`
- `SEV_WARN = 13`
- `SEV_ERROR = 17`

## Permissions
- Only: `alloc, clock`

## Dependencies
- `std/alloc` (allow: `alloc`)
- `std/time` (allow: `clock`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `sev_text(sev: int) -> bytes`

Maps an OpenTelemetry severity number (`5`, `9`, `13`, `17`) to its canonical severity string
(`"DEBUG"`, `"INFO"`, `"WARN"`, `"ERROR"`).

| sev | returns |
| --- | --- |
| 5 | "DEBUG" |
| 9 | "INFO" |
| 13 | "WARN" |
| 17 | "ERROR" |

### `format_json_log_at(ts_ns: int, sev: int, ctx: ext/otel/context::TraceCtx, msg: bytes) -> bytes`

Formats a newline-terminated structured JSON log line carrying `timestamp_ns`, `severity`, `body`,
and (when `ctx.valid` is `true`) `trace_id`, `span_id`, and `trace_flags`.

- Returns `len(result) >= 2`

### `format_json_log(sev: int, ctx: ext/otel/context::TraceCtx, msg: bytes) -> bytes`

Stamps `std/time/clock::now_ns()` and formats a trace-correlated JSON log line.

- Returns `len(result) >= 2`

### `format_otlp_log_record(ts_ns: int, sev: int, ctx: ext/otel/context::TraceCtx, msg: bytes) -> bytes`

Serializes a single OTLP/HTTP JSON `LogRecord` object (`timeUnixNano`, `severityNumber`,
`severityText`, `body`, and optional `traceId`/`spanId`/`flags`).

- Returns `len(result) >= 2`
