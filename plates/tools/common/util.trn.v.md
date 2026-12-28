# tools/common/util

Pure string, path, JSON escaping, SMT query scanning, and sibling binary resolution helpers shared across all five capability-scoped `terrane` tool binaries.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `cli/argv` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `release_version() -> bytes`

Returns the Terrane release version string (`"1.0.0-rc.1"`).

- Returns `5 <= len(result) and len(result) <= 64`

| returns |
| --- |
| "1.0.0-rc.1" |

### `has_suffix(s: bytes, suf: bytes) -> bool`

Returns `true` iff `s` ends with `suf`.

| s | suf | returns |
| --- | --- | --- |
| "foo.trn.v.md" | ".trn.v.md" | true |
| "foo.trn" | ".trn.v.md" | false |
| "a" | "" | true |

### `has_substring(hay: bytes, needle: bytes) -> bool`

Returns `true` iff `needle` appears anywhere inside `hay`.

| hay | needle | returns |
| --- | --- | --- |
| "plates/std/core" | "std" | true |
| "plates/std/core" | "net" | false |
| "abc" | "" | true |

### `join_path(dir: bytes, name: bytes) -> bytes`

Joins `dir` and `name` with `'/'` unless `dir` already ends with `'/'`.

- Returns `len(result) >= 0`

| dir | name | returns |
| --- | --- | --- |
| "plates" | "std" | "plates/std" |
| "plates/" | "std" | "plates/std" |

### `path_join2(a: bytes, b: bytes) -> bytes`

Joins `a` and `b` with `'/'`, returning `b` when `a` is empty or `"."`.

- Returns `len(result) >= 0`

| a | b | returns |
| --- | --- | --- |
| "" | "foo" | "foo" |
| "." | "foo" | "foo" |
| "plates" | "std" | "plates/std" |

### `resolve_companion_trn(spec_path: bytes) -> bytes`

Derives `<dir>/.trn/<stem>.trn` (or `<dir>\.trn\<stem>.trn` for backslash-separated Windows paths) from `<dir>/<stem>.trn.v.md`.

- Returns `len(result) >= 9`

| spec_path | returns |
| --- | --- |
| "plates/std/core/fmt.trn.v.md" | "plates/std/core/.trn/fmt.trn" |
| "math.trn.v.md" | ".trn/math.trn" |
| "C:\\repo\\math.trn.v.md" | "C:\\repo\\.trn\\math.trn" |

### `resolve_companion_stem(spec_path: bytes) -> bytes`

Derives `<dir>/.trn/<stem>` (without `.trn` extension) from `<dir>/<stem>.trn.v.md`.

- Returns `len(result) >= 5`

| spec_path | returns |
| --- | --- |
| "plates/std/core/fmt.trn.v.md" | "plates/std/core/.trn/fmt" |
| "math.trn.v.md" | ".trn/math" |

### `skip_u32_str(b: bytes, pos: int) -> int`

Skips a `u32_le`-length-prefixed byte slice at `b[pos..]`, returning the next offset or `-1` on bounds error.

- Returns `result >= -1`

| b | pos | returns |
| --- | --- | --- |
| b"\x03\x00\x00\x00abc" | 0 | 7 |
| b"\x09\x00\x00\x00abc" | 0 | -1 |

### `sibling_tool_path(self_exe: bytes, tool_name: bytes, is_windows: bool) -> bytes`

Resolves sibling tool executable path `<dir>/<tool_name>[.exe]` from `self_exe` (handling both `'/'` and `'\\'` separators and preserving `.exe` on Windows).

- Returns `len(result) >= 0`

| self_exe | tool_name | is_windows | returns |
| --- | --- | --- | --- |
| "/usr/local/bin/terrane" | "terrane-build" | false | "/usr/local/bin/terrane-build" |
| "C:\\terrane\\bin\\terrane.exe" | "terrane-verify" | true | "C:\\terrane\\bin\\terrane-verify.exe" |
| "terrane" | "terrane-net" | false | "terrane-net" |

### `tool_name_for_id(tool_id: int) -> bytes`

Returns the sibling binary stem for a `cli/argv/router::tool_for_cmd` ID (`1`..`4`).

- Returns `len(result) >= 0`

| tool_id | returns |
| --- | --- |
| 1 | "terrane-verify" |
| 2 | "terrane-build" |
| 3 | "terrane-net" |
| 4 | "terrane-mcp" |
| 0 | "" |

### `is_unsat_response(out: bytes) -> bool`

Returns `true` iff `out` begins with `"unsat"`.

| out | returns |
| --- | --- |
| "unsat\n" | true |
| "sat\n" | false |

### `is_all_unsat_lines(out: bytes, expected: int) -> bool`

Returns `true` iff `out` contains exactly `expected` (`1..=4096`) `"unsat"` response lines (LF or CRLF) with no extra non-whitespace output.

| out | expected | returns |
| --- | --- | --- |
| "unsat\n" | 1 | true |
| "unsat\nunsat\n" | 2 | true |
| "unsat\r\nunsat\r\n" | 2 | true |
| "unsat\nsat\n" | 2 | false |
| "unsat\n" | 2 | false |
| "unsat\nunsat\n" | 1 | false |
| "unsatx\n" | 1 | false |

### `parse_smt_batch_statuses(out: bytes, expected: int, dst: buf) -> bool`

Parses `out` as exactly `expected` (`1..=4096`) Z3 status lines (`"unsat"` -> `1`, `"sat"` -> `2`, `"unknown"` -> `3`) into `dst[0..expected]`, returning `false` on any malformed line or count mismatch.

- Given `len(dst) >= expected`

### `find_next_query(smt: bytes, from: int) -> int`

Finds the next `;@@QUERY` line header starting at or after `from`, returning `-1` if none exists.

- Returns `result >= -1`

| smt | from | returns |
| --- | --- | --- |
| ";@@QUERY 1\n(check-sat)\n;@@QUERY 2\n" | 0 | 0 |
| ";@@QUERY 1\n(check-sat)\n;@@QUERY 2\n" | 8 | 23 |
| "nothing here" | 0 | -1 |

### `push_json_str(out: std/alloc/str_buf::StrBuf, s: bytes, start: int, length: int) -> unit`

Appends `s[start..start+length]` as a JSON-escaped double-quoted string into `out`.

### `push_bytes_lit(out: std/alloc/str_buf::StrBuf, data: bytes) -> unit`

Appends `data` as a Terrane IR escaped string literal (`"...\xHH..."`) into `out`.
