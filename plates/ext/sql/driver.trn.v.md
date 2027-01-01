# ext/sql/driver

Z3-verified SQL dialect normalization (`?1` SQLite, `$1` Postgres, `?` MySQL, `@p1` MSSQL),
canonical `:1`/`:2` placeholder rewriting (skipping string literals and `--` comments),
read-only SQL capability guard (`sql_is_read_only`), safe identifier quoting, and typed
parameter-list TLV packing (`params_*`) for zero-interpolation parameterized execution.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Constants
- `DIALECT_SQLITE = 1`
- `DIALECT_POSTGRES = 2`
- `DIALECT_MYSQL = 3`
- `DIALECT_MSSQL = 4`
- `DIALECT_CLICKHOUSE = 5`
- `DIALECT_CASSANDRA = 6`
- `PARAM_NULL = 0`
- `PARAM_INT = 1`
- `PARAM_TEXT = 2`
- `PARAM_BOOL = 3`

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` dialect placeholder rewriter and typed TLV parameter builder (`params_new`, `params_push_int`, `params_push_text`, `params_push_bool`, `params_push_null`) shared across `ext/postgres`, `ext/mysql`, `ext/mssql`, `ext/sqlite`, `ext/libsql`, `ext/cel/sql`, and `terrane gen --from sql`.

## Behavior

### `dialect_from_name(name: bytes) -> int`
Maps dialect name (`"sqlite"`, `"postgres"`, `"postgresql"`, `"mysql"`, `"mssql"`, `"sqlserver"`, `"clickhouse"`, `"cassandra"`, `"scylla"`, `"scylladb"`, `"cql"`) to `1..=6`, or `0` if unknown.
- Returns `0 <= result <= 6`

| name | returns |
| --- | --- |
| "sqlite" | 1 |
| "postgres" | 2 |
| "mysql" | 3 |
| "mssql" | 4 |
| "clickhouse" | 5 |
| "cassandra" | 6 |
| "scylla" | 6 |
| "oracle" | 0 |

### `dialect_name(dialect: int) -> bytes`
Returns the canonical lowercase dialect name for `1..=6`, or `""` if unknown.

| dialect | returns |
| --- | --- |
| 1 | "sqlite" |
| 2 | "postgres" |
| 3 | "mysql" |
| 4 | "mssql" |
| 5 | "clickhouse" |
| 6 | "cassandra" |
| 0 | "" |

### `rewrite_placeholders(sql_template: bytes, dialect: int) -> bytes`
Rewrites canonical `:1`, `:2`, ... bind placeholders outside `'...'` string literals and `--` line
comments into dialect-specific placeholders (`?1` SQLite, `$1` Postgres, `?` MySQL, `@p1` MSSQL).

| sql_template | dialect | returns |
| --- | --- | --- |
| "SELECT * FROM users WHERE id = :1 AND active = :2" | 1 | "SELECT * FROM users WHERE id = ?1 AND active = ?2" |
| "SELECT * FROM users WHERE id = :1 AND active = :2" | 2 | "SELECT * FROM users WHERE id = $1 AND active = $2" |
| "SELECT * FROM users WHERE id = :1 AND active = :2" | 3 | "SELECT * FROM users WHERE id = ? AND active = ?" |
| "SELECT * FROM users WHERE id = :1 AND active = :2" | 4 | "SELECT * FROM users WHERE id = @p1 AND active = @p2" |
| "SELECT * FROM users WHERE id = :1 AND active = :2" | 5 | "SELECT * FROM users WHERE id = {p1:String} AND active = {p2:String}" |
| "SELECT * FROM users WHERE id = :1 AND active = :2" | 6 | "SELECT * FROM users WHERE id = ? AND active = ?" |
| "SELECT ':1' AS lit, id FROM t WHERE id = :1" | 2 | "SELECT ':1' AS lit, id FROM t WHERE id = $1" |

### `count_placeholders(sql_template: bytes) -> int`
Returns the highest 1-based `:N` placeholder index referenced outside string literals and comments (`0` if none).
- Returns `result >= 0`

| sql_template | returns |
| --- | --- |
| "SELECT * FROM users" | 0 |
| "SELECT * FROM users WHERE id = :1 AND age >= :2" | 2 |
| "SELECT ':99' FROM users WHERE id = :1" | 1 |

### `sql_is_read_only(sql_template: bytes) -> bool`
Returns `true` iff `sql_template` is a single read-only query (`SELECT`, `WITH`, `VALUES`, or `EXPLAIN`)
with no stacked semicolons and no mutating SQL keywords (`INSERT`, `UPDATE`, `DELETE`, `DROP`, `ALTER`,
`CREATE`, `TRUNCATE`, `REPLACE`, `ATTACH`, `PRAGMA`) outside single-quoted string literals.

| sql_template | returns |
| --- | --- |
| "SELECT id, email FROM users WHERE id = :1" | true |
| "SELECT 'DELETE FROM users' AS note FROM users" | true |
| "INSERT INTO users(email) VALUES(:1)" | false |
| "SELECT 1; DROP TABLE users" | false |
| "UPDATE users SET active = 0 WHERE id = :1" | false |

### `sql_quote_ident(ident: bytes, dialect: int) -> bytes`
Safely quotes an ASCII SQL identifier (`[A-Za-z_][A-Za-z0-9_]*`, `<= 128` bytes) for `dialect`,
returning `""` if invalid.

| ident | dialect | returns |
| --- | --- | --- |
| "users" | 1 | "\"users\"" |
| "users" | 2 | "\"users\"" |
| "users" | 3 | "`users`" |
| "users" | 4 | "[users]" |
| "users" | 5 | "`users`" |
| "users" | 6 | "\"users\"" |
| "bad;drop" | 1 | "" |

### `params_new() -> bytes`
Returns an empty packed SQL parameter list (`[u32_le count = 0]`).
- Returns `len(result) == 4`

### `params_push_null(plist: bytes) -> bytes`
Appends a `PARAM_NULL` entry to `plist` and increments its parameter count.
- Returns `len(result) >= 5`

### `params_push_int(plist: bytes, val: int) -> bytes`
Appends a `PARAM_INT` 64-bit signed integer entry to `plist`.
- Returns `len(result) >= 13`

### `params_push_bool(plist: bytes, val: bool) -> bytes`
Appends a `PARAM_BOOL` entry (`0` or `1`) to `plist`.
- Returns `len(result) >= 6`

### `params_push_text(plist: bytes, val: bytes) -> bytes`
Appends a length-prefixed `PARAM_TEXT` UTF-8 entry to `plist`.
- Returns `len(result) >= 9`

### `params_count(plist: bytes) -> int`
Returns the number of bound parameters in `plist` (`0` if invalid).
- Returns `result >= 0`

| plist | returns |
| --- | --- |
| "" | 0 |
| "\x02\x00\x00\x00\x00\x00" | 2 |

### `params_kind_at(plist: bytes, idx: int) -> int`
Returns the parameter kind tag (`0..=3`) at 0-based `idx`, or `-1` if out of bounds.
- Returns `-1 <= result <= 3`

| plist | idx | returns |
| --- | --- | --- |
| "\x01\x00\x00\x00\x03\x01" | 0 | 3 |
| "\x01\x00\x00\x00\x03\x01" | 1 | -1 |

### `params_int_at(plist: bytes, idx: int) -> int`
Returns the `int` value of parameter `idx` (`PARAM_INT` or `0`/`1` for `PARAM_BOOL`, `0` otherwise).

| plist | idx | returns |
| --- | --- | --- |
| "\x01\x00\x00\x00\x03\x01" | 0 | 1 |
| "\x01\x00\x00\x00\x03\x00" | 0 | 0 |

### `params_text_at(plist: bytes, idx: int) -> bytes`
Returns the UTF-8 text value of `PARAM_TEXT` parameter `idx`, or `""` otherwise.

| plist | idx | returns |
| --- | --- | --- |
| "\x01\x00\x00\x00\x02\x02\x00\x00\x00hi" | 0 | "hi" |
| "" | 0 | "" |

### `param_buf_new(cap: int) -> ParamBuf`
Allocates a mutable `O(P)` TLV parameter builder (`cap` initial byte capacity).
- Returns `result.count == 0`

### `param_buf_push_null(pb: ParamBuf) -> unit`
Appends a `PARAM_NULL` entry to `pb` in amortized `O(1)`.
- Unchecked: `mutates ParamBuf in-place; covered by ext/sql unit tests`

### `param_buf_push_int(pb: ParamBuf, val: int) -> unit`
Appends a `PARAM_INT` 64-bit signed integer entry to `pb` in amortized `O(1)`.
- Unchecked: `mutates ParamBuf in-place; covered by ext/sql unit tests`

### `param_buf_push_bool(pb: ParamBuf, val: bool) -> unit`
Appends a `PARAM_BOOL` entry (`0` or `1`) to `pb` in amortized `O(1)`.
- Unchecked: `mutates ParamBuf in-place; covered by ext/sql unit tests`

### `param_buf_push_text(pb: ParamBuf, val: bytes) -> unit`
Appends a length-prefixed `PARAM_TEXT` UTF-8 entry to `pb` in amortized `O(len(val))`.
- Unchecked: `mutates ParamBuf in-place; covered by ext/sql unit tests`

### `param_buf_finish(pb: ParamBuf) -> bytes`
Finalizes `pb` into a packed TLV byte slice (`[u32_le count][entries...]`).
- Returns `len(result) >= 4`

### `params_cursor_kind(plist: bytes, pos: int) -> int`
Reads the `PARAM_*` tag at byte offset `pos` in `plist` in `O(1)`, or returns `-1` if out of bounds or invalid.
- Returns `-1 <= result <= 3`

| plist | pos | returns |
| --- | --- | --- |
| "\x01\x00\x00\x00\x03\x01" | 4 | 3 |
| "\x01\x00\x00\x00\x03\x01" | 6 | -1 |

### `params_cursor_int(plist: bytes, pos: int) -> int`
Reads the `int`/`bool` payload at byte offset `pos` in `plist` in `O(1)` (`0` otherwise).

| plist | pos | returns |
| --- | --- | --- |
| "\x01\x00\x00\x00\x03\x01" | 4 | 1 |

### `params_cursor_text(plist: bytes, pos: int) -> bytes`
Reads the UTF-8 `PARAM_TEXT` slice at byte offset `pos` in `plist` in `O(1)` (`""` otherwise).

| plist | pos | returns |
| --- | --- | --- |
| "\x01\x00\x00\x00\x02\x02\x00\x00\x00hi" | 4 | "hi" |

### `params_cursor_next(plist: bytes, pos: int) -> int`
Advances byte cursor `pos` past the TLV entry at `pos` in `O(1)`, returning the next offset (`> pos` and `<= len(plist)`) or `-1` if malformed/out of bounds.
- Returns `result == -1 or (result > pos and result <= len(plist))`

| plist | pos | returns |
| --- | --- | --- |
| "\x01\x00\x00\x00\x03\x01" | 4 | 6 |
| "\x01\x00\x00\x00\x02\x02\x00\x00\x00hi" | 4 | 11 |
| "" | 4 | -1 |
