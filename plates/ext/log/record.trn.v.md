# ext/log/record

Pure-`alloc` structured log record formatters (JSONL and ANSI-colored pretty TTY) and scoped
`LogBuf` accumulator (`Only: alloc`) allowing sandboxed domain and handler modules to record
structured log events with zero `io` or `net` permissions.

## Constants
- `LVL_DEBUG = 5`
- `LVL_INFO = 9`
- `LVL_WARN = 13`
- `LVL_ERROR = 17`
- `LVL_OFF = 99`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/otel` (allow: `alloc`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `parse_log_level(raw: bytes) -> int`

Parses a case-insensitive log level string (`"debug"`, `"info"`, `"warn"`/`"warning"`, `"error"`,
`"off"`), returning the canonical OTel severity number (defaulting to `LVL_INFO` = `9`).

| raw | returns |
| --- | --- |
| "debug" | 5 |
| "INFO" | 9 |
| "warn" | 13 |
| "WARNING" | 13 |
| "error" | 17 |
| "off" | 99 |
| "unknown" | 9 |

### `log_level_name(level: int) -> bytes`

Returns the canonical uppercase name for `level` (`"DEBUG"`, `"INFO"`, `"WARN"`, `"ERROR"`, `"OFF"`).

| level | returns |
| --- | --- |
| 5 | "DEBUG" |
| 9 | "INFO" |
| 13 | "WARN" |
| 17 | "ERROR" |
| 99 | "OFF" |

### `format_log_json_line(ts_ns: int, level: int, target: bytes, msg: bytes, fields_json: bytes, trace: ext/otel/context::TraceCtx, req_id: bytes) -> bytes`

Formats a newline-terminated structured JSON log line including `timestamp_ns`, `level`, `target`,
`msg`, optional `req_id`, optional W3C `trace_id`/`span_id`, and optional raw JSON object `fields`.

- Returns `len(result) >= 2`

### `format_log_pretty_line(ts_ns: int, level: int, target: bytes, msg: bytes, fields_json: bytes, trace: ext/otel/context::TraceCtx, req_id: bytes, use_color: bool) -> bytes`

Formats a human-readable newline-terminated log line (`[LEVEL] target: msg ...`), applying ANSI SGR
severity colors when `use_color` is `true` and plain text when `false`.

- Returns `len(result) >= 2`

### `log_buf_new() -> LogBuf`

Creates an empty pure-`alloc` `LogBuf` for recording structured log events without `io` permissions.

### `log_buf_push(b: LogBuf, level: int, target: bytes, msg: bytes, fields_json: bytes) -> unit`

Appends a structured log record to `b` (bounded to 512 entries per buffer).

### `log_buf_debug(b: LogBuf, target: bytes, msg: bytes) -> unit`

Appends a `LVL_DEBUG` log entry to `b`.

### `log_buf_info(b: LogBuf, target: bytes, msg: bytes) -> unit`

Appends a `LVL_INFO` log entry to `b`.

### `log_buf_warn(b: LogBuf, target: bytes, msg: bytes) -> unit`

Appends a `LVL_WARN` log entry to `b`.

### `log_buf_error(b: LogBuf, target: bytes, msg: bytes) -> unit`

Appends a `LVL_ERROR` log entry to `b`.

### `log_buf_count(b: LogBuf) -> int`

Returns the number of buffered log records currently stored in `b`.

- Returns `result >= 0`

### `log_buf_clear(b: LogBuf) -> unit`

Resets `b` to empty after flushing.
