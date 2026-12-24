# ext/influxdb/line

Pure, Z3-verified InfluxDB Line Protocol escaping and point serializer (`Only: alloc`). Escapes
measurement names, tag keys/values, field keys, and quoted string field values while stripping
control/newline injection bytes.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 1 MB
- Fuel: <= 2,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `influx_escape_measurement(s: bytes) -> bytes`
Escapes `,`, ` `, and `\` for an InfluxDB Line Protocol measurement name (omitting CR/LF).

| s | returns |
| --- | --- |
| "cpu,load avg" | "cpu\\,load\\ avg" |
| "temp" | "temp" |

### `influx_escape_tag(s: bytes) -> bytes`
Escapes `,`, `=`, ` `, and `\` for InfluxDB Line Protocol tag keys, tag values, and field keys
(omitting CR/LF).

| s | returns |
| --- | --- |
| "us-east=1,a b" | "us-east\\=1\\,a\\ b" |
| "host01" | "host01" |

### `influx_escape_str_field(s: bytes) -> bytes`
Encodes a double-quoted InfluxDB Line Protocol string field value escaping `"` and `\` (omitting
CR/LF).

| s | returns |
| --- | --- |
| "ok \"hi\"\\x" | "\"ok \\\"hi\\\"\\\\x\"" |
| "" | "\"\"" |

### `influx_point_i64(measurement: bytes, tags_csv: bytes, field_key: bytes, val: int, ts_ns: int) -> bytes`
Formats a single InfluxDB Line Protocol integer point (`<meas>[,<tags_csv>] <field>=<val>i[ <ts_ns>]`),
omitting the timestamp when `ts_ns <= 0` and returning `""` if `measurement` or `field_key` is empty.

| measurement | tags_csv | field_key | val | ts_ns | returns |
| --- | --- | --- | --- | --- | --- |
| "cpu" | "host=a,region=us" | "usage" | 42 | 1700000000000000000 | "cpu,host=a,region=us usage=42i 1700000000000000000" |
| "mem" | "" | "free" | 1024 | 0 | "mem free=1024i" |
| "" | "" | "x" | 1 | 0 | "" |

### `influx_point_str(measurement: bytes, tags_csv: bytes, field_key: bytes, val: bytes, ts_ns: int) -> bytes`
Formats a single InfluxDB Line Protocol string point (`<meas>[,<tags_csv>] <field>="<esc>"[ <ts_ns>]`),
returning `""` if `measurement` or `field_key` is empty.

| measurement | tags_csv | field_key | val | ts_ns | returns |
| --- | --- | --- | --- | --- | --- |
| "events" | "svc=api" | "msg" | "hello \"world\"" | 0 | "events,svc=api msg=\"hello \\\"world\\\"\"" |
| "" | "" | "msg" | "x" | 0 | "" |

### `influx_point_bool(measurement: bytes, tags_csv: bytes, field_key: bytes, val: bool, ts_ns: int) -> bytes`
Formats a single InfluxDB Line Protocol boolean point (`<meas>[,<tags_csv>] <field>=true|false[ <ts_ns>]`),
returning `""` if `measurement` or `field_key` is empty.

| measurement | tags_csv | field_key | val | ts_ns | returns |
| --- | --- | --- | --- | --- | --- |
| "health" | "node=n1" | "up" | true | 100 | "health,node=n1 up=true 100" |
| "health" | "" | "up" | false | 0 | "health up=false" |
| "" | "" | "up" | true | 0 | "" |
