# tools/common/symbolize

Pure-Terrane, cross-platform native binary crash symbolicator for `terrane symbolize`.
Inspects ELF64 (Linux x86-64 / ARM64), Mach-O 64 (macOS ARM64), and PE32+ (Windows x86-64)
executables natively via embedded `TRNSYMT1` function tables and `TRNLINE1` source line tables—with
zero external tools (`addr2line`, `atos`, or `dbghelp.dll`) required.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)
- `tools/common` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 16 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `sym_detect_format(bin: bytes) -> int`

Detects the native executable container format from header magic bytes (`1` = ELF64, `2` = Mach-O 64,
`3` = PE32+, `0` = unknown).

- Returns `0 <= result <= 3`

| bin | returns |
| --- | --- |
| b"\x7fELF\x02\x01\x01\x00" | 1 |
| b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01" | 2 |
| b"MZ\x90\x00" | 3 |
| "plain" | 0 |

### `sym_default_base(bin: bytes) -> int`

Returns the default `.text` base virtual address for `bin` (`e_entry` for ELF64, `0x100001000`
for Mach-O 64, `0x140001000` for PE32+, or `0` for unknown binaries).

- Returns `0 <= result <= 1000000000000000`

| bin | returns |
| --- | --- |
| b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01" | 4294971392 |
| b"MZ\x90\x00" | 5368713216 |
| "" | 0 |

### `sym_parse_hex(s: bytes, start: int, end: int, ok: buf) -> int`

Parses an unsigned hexadecimal value (`0x...`, `+0x...`, or raw hex digits) from `s[start..end]`,
setting `ok[0] = 1` on success or `ok[0] = 0` on invalid syntax or overflow.

- Given `0 <= start <= end <= len(s) and len(ok) >= 1`
- Returns `result >= 0`

| s | start | end | ok | returns |
| --- | --- | --- | --- | --- |
| "0x400078" | 0 | 8 | [0] | 4194424 |
| "+0x14" | 0 | 5 | [0] | 20 |
| "xyz" | 0 | 3 | [0] | 0 |

### `sym_format_list(bin: bytes, base_override: int, json_out: bool) -> bytes`

Formats the complete embedded symbol and line table listing for `bin` as human-readable text or
JSON (using `base_override` when `>= 0`).

- Given `len(bin) <= 67108864 and -1 <= base_override <= 1000000000000000`
- Returns `len(result) >= 1`

| bin | base_override | json_out | returns |
| --- | --- | --- | --- |
| "" | -1 | true | "{\"ok\":false,\"error\":\"no TRNSYMT1 symbol table found in binary\"}\n" |

### `sym_format_queries(bin: bytes, queries_nul: bytes, base_override: int, json_out: bool) -> bytes`

Symbolicates NUL-delimited address or `fn+0xNN` queries against `bin`, returning resolved
`fn (+0xNN) at file:line` lines or structured JSON.

- Given `len(bin) <= 67108864 and len(queries_nul) <= 65536 and -1 <= base_override <= 1000000000000000`
- Returns `len(result) >= 1`

| bin | queries_nul | base_override | json_out | returns |
| --- | --- | --- | --- | --- |
| "" | "0x400078" | -1 | true | "{\"ok\":false,\"error\":\"no TRNSYMT1 symbol table found in binary\"}\n" |

### `sym_format_trace(bin: bytes, trace_text: bytes, base_override: int, json_out: bool) -> bytes`

Symbolicates a multi-line crash log or backtrace (enriching both Terrane `fn (+0xNN)` frames and
raw `0x...` hex PCs with `<file>:<line>`), returning annotated text or structured JSON.

- Given `len(bin) <= 67108864 and len(trace_text) <= 1048576 and -1 <= base_override <= 1000000000000000`
- Returns `len(result) >= 1`

| bin | trace_text | base_override | json_out | returns |
| --- | --- | --- | --- | --- |
| "" | "0x400078" | -1 | true | "{\"ok\":false,\"error\":\"no TRNSYMT1 symbol table found in binary\"}\n" |
