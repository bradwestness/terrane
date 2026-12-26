# ffi/dbus_wire

Pure, Z3-verified D-Bus 1.0 little-endian wire protocol codec (`Only: alloc`, zero `ffi`) for
Linux desktop services:
- Framing & header parsing (`dbus_msg_total_len`, `dbus_parse_header`, `dbus_read_string_at`,
  `dbus_read_second_string`)
- Low-level marshaling helpers (`dbus_w_pad`, `dbus_w_u32`, `dbus_w_str`, `dbus_w_sig`,
  `dbus_w_var_str`, `dbus_w_var_obj`, `dbus_w_var_bool`, `dbus_w_var_u32`, `dbus_w_array8`,
  `dbus_rd_u32`, `dbus_eq_bytes`)
- Message builders (`dbus_build_hello`, `dbus_build_call_s`, `dbus_build_call_ss`,
  `dbus_build_method_return`, `dbus_build_error`, `dbus_build_signal`, `dbus_body_single_str`,
  `dbus_body_single_bool`)
- `org.freedesktop.portal.Settings` `color-scheme` reply & live `SettingChanged` signal parser

## Constants
- `DBUS_TYPE_METHOD_CALL = 1`
- `DBUS_TYPE_METHOD_RETURN = 2`
- `DBUS_TYPE_ERROR = 3`
- `DBUS_TYPE_SIGNAL = 4`
- `DBUS_COLOR_UNKNOWN = -1`
- `DBUS_COLOR_DEFAULT = 0`
- `DBUS_COLOR_DARK = 1`
- `DBUS_COLOR_LIGHT = 2`

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 1,500,000
- Max fn params: <= 10
- Overflow: checked

## Behavior

### `dbus_align(pos: int, align: int) -> int`
Rounds non-negative offset `pos` up to the next multiple of `align` (`1`, `2`, `4`, or `8`).
- Given `pos >= 0 and pos <= 10000000 and (align == 1 or align == 2 or align == 4 or align == 8)`
- Returns `result >= pos and result < pos + align`

| pos | align | returns |
| --- | --- | --- |
| 0 | 8 | 0 |
| 1 | 4 | 4 |
| 4 | 4 | 4 |
| 17 | 8 | 24 |

### `dbus_rd_u32(b: bytes, off: int) -> int`
Reads a little-endian 32-bit unsigned integer at `off`.
- Given `off >= 0 and off + 4 <= len(b)`
- Returns `0 <= result <= 4294967295`

| b | off | returns |
| --- | --- | --- |
| b"\x01\x02\x00\x00" | 0 | 513 |
| b"\x00\x00\x00\x00" | 0 | 0 |

### `dbus_eq_bytes(a: bytes, b: bytes) -> bool`
Returns `true` iff `a` and `b` have identical byte contents.
- Unchecked: `byte-slice equality helper`

### `dbus_msg_total_len(buf: bytes) -> int`
Inspects the first 16 bytes of a little-endian D-Bus 1.0 message header and returns the total
framed byte length (`header + padding + body`), or `-1` if `len(buf) < 16` or malformed.
- Returns `result == -1 or result >= 16`

| buf | returns |
| --- | --- |
| "" | -1 |
| b"l\x01\x00\x01\x04\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00" | 20 |

### `dbus_hex_uid(uid: int) -> bytes`
Encodes decimal ASCII UID as lowercase hex pairs required by D-Bus `AUTH EXTERNAL <hex>`.
- Given `uid >= 0 and uid <= 2147483647`
- Returns `len(result) >= 2`

| uid | returns |
| --- | --- |
| 0 | "30" |
| 1000 | "31303030" |

### `dbus_w_pad(b: std/alloc/str_buf::StrBuf, align: int) -> unit`
Appends zero padding bytes to `b` until `b.count` is aligned to `align`.
- Given `align == 1 or align == 2 or align == 4 or align == 8`
- Unchecked: `mutates StrBuf alignment padding`

### `dbus_w_u32(b: std/alloc/str_buf::StrBuf, v: int) -> unit`
Appends a 4-byte-aligned little-endian `u32` to `b`.
- Unchecked: `mutates StrBuf`

### `dbus_w_str(b: std/alloc/str_buf::StrBuf, s: bytes) -> unit`
Appends a D-Bus `s` string (`u32 len` + bytes + NUL) to `b`.
- Unchecked: `mutates StrBuf`

### `dbus_w_sig(b: std/alloc/str_buf::StrBuf, s: bytes) -> unit`
Appends a D-Bus `g` signature (`u8 len` + bytes + NUL) to `b`.
- Given `len(s) <= 255`
- Unchecked: `mutates StrBuf`

### `dbus_w_var_str(b: std/alloc/str_buf::StrBuf, s: bytes) -> unit`
Appends a D-Bus variant `v` containing string `s`.
- Unchecked: `mutates StrBuf`

### `dbus_w_var_obj(b: std/alloc/str_buf::StrBuf, s: bytes) -> unit`
Appends a D-Bus variant `v` containing object path `s`.
- Unchecked: `mutates StrBuf`

### `dbus_w_var_bool(b: std/alloc/str_buf::StrBuf, v: bool) -> unit`
Appends a D-Bus variant `v` containing boolean `v`.
- Unchecked: `mutates StrBuf`

### `dbus_w_var_u32(b: std/alloc/str_buf::StrBuf, v: int) -> unit`
Appends a D-Bus variant `v` containing `u32` `v`.
- Unchecked: `mutates StrBuf`

### `dbus_w_array8(dst: std/alloc/str_buf::StrBuf, payload: bytes) -> unit`
Appends a D-Bus array of 8-byte-aligned elements (`u32 len` + 8-byte pad + `payload`).
- Unchecked: `mutates StrBuf`

### `dbus_build_hello(serial: int) -> bytes`
Builds an `org.freedesktop.DBus.Hello` method call message with `serial`.
- Given `serial >= 1 and serial <= 2147483647`
- Returns `len(result) >= 64`

### `dbus_build_call_s(serial: int, dest: bytes, path: bytes, iface: bytes, member: bytes, arg0: bytes) -> bytes`
Builds a D-Bus method call with a single `s` argument.
- Given `serial >= 1 and serial <= 2147483647 and len(dest) <= 255 and len(path) <= 255 and len(iface) <= 255 and len(member) <= 255 and len(arg0) <= 1024`
- Returns `len(result) >= 32`

### `dbus_build_call_ss(serial: int, dest: bytes, path: bytes, iface: bytes, member: bytes, arg0: bytes, arg1: bytes) -> bytes`
Builds a D-Bus method call with two `s` arguments (such as `Settings.Read`).
- Given `serial >= 1 and serial <= 2147483647 and len(dest) <= 255 and len(path) <= 255 and len(iface) <= 255 and len(member) <= 255 and len(arg0) <= 512 and len(arg1) <= 512`
- Returns `len(result) >= 32`

### `dbus_build_method_return(serial: int, reply_serial: int, dest: bytes, sig: bytes, body: bytes) -> bytes`
Builds a `METHOD_RETURN` reply message with optional signature and pre-marshaled body bytes.
- Given `serial >= 1 and serial <= 2147483647 and reply_serial >= 1 and reply_serial <= 2147483647 and len(dest) <= 255 and len(sig) <= 64 and len(body) <= 65536`
- Returns `len(result) >= 24`

### `dbus_build_error(serial: int, reply_serial: int, dest: bytes, err_name: bytes, err_msg: bytes) -> bytes`
Builds an `ERROR` reply message with `err_name` and string message `err_msg`.
- Given `serial >= 1 and serial <= 2147483647 and reply_serial >= 1 and reply_serial <= 2147483647 and len(dest) <= 255 and len(err_name) <= 255 and len(err_msg) <= 512`
- Returns `len(result) >= 24`

### `dbus_build_signal(serial: int, path: bytes, iface: bytes, member: bytes) -> bytes`
Builds a zero-argument D-Bus `SIGNAL` message.
- Given `serial >= 1 and serial <= 2147483647 and len(path) <= 255 and len(iface) <= 255 and len(member) <= 255`
- Returns `len(result) >= 24`

### `dbus_parse_header(msg: bytes) -> DbusHeader`
Parses D-Bus 1.0 header fields safely from a complete framed message.
- Unchecked: `returns structured header record parsed from wire bytes`

### `dbus_read_string_at(body: bytes, off: int) -> bytes`
Reads a 4-byte-aligned D-Bus `s` string starting at or after `off`, returning `""` on bounds error.
- Given `off >= 0 and off <= len(body)`
- Returns `len(result) <= len(body)`

| body | off | returns |
| --- | --- | --- |
| "" | 0 | "" |
| b"\x02\x00\x00\x00hi\x00" | 0 | "hi" |

### `dbus_read_second_string(body: bytes) -> bytes`
Reads the second `s` argument from an `ss` D-Bus message body.
- Returns `len(result) <= len(body)`

| body | returns |
| --- | --- |
| "" | "" |
| b"\x01\x00\x00\x00a\x00\x00\x00\x02\x00\x00\x00ok\x00" | "ok" |

### `dbus_portal_parse_color_scheme(body: bytes) -> int`
Parses the `v` (wrapping `v` wrapping `u`) reply from `org.freedesktop.portal.Settings.Read` for
`color-scheme`, returning `DBUS_COLOR_DARK` (`1`), `DBUS_COLOR_LIGHT` (`2`), `DBUS_COLOR_DEFAULT`
(`0`), or `DBUS_COLOR_UNKNOWN` (`-1`).
- Returns `result >= -1 and result <= 2`

| body | returns |
| --- | --- |
| "" | -1 |
| b"\x01v\x00\x01u\x00\x00\x00\x01\x00\x00\x00" | 1 |
| b"\x01v\x00\x01u\x00\x00\x00\x02\x00\x00\x00" | 2 |

### `dbus_portal_parse_setting_changed(body: bytes) -> int`
Parses a `SettingChanged(s ns, s key, v val)` signal body for `org.freedesktop.appearance` /
`color-scheme`, returning `DBUS_COLOR_DARK` (`1`), `DBUS_COLOR_LIGHT` (`2`), `DBUS_COLOR_DEFAULT`
(`0`), or `DBUS_COLOR_UNKNOWN` (`-1`).
- Returns `result >= -1 and result <= 2`

| body | returns |
| --- | --- |
| "" | -1 |
| b"\x1a\x00\x00\x00org.freedesktop.appearance\x00\x00\x0c\x00\x00\x00color-scheme\x00\x01u\x00\x01\x00\x00\x00" | 1 |

### `dbus_body_single_str(s: bytes) -> bytes`
Marshals a single D-Bus `s` string body.
- Given `len(s) <= 8192`
- Returns `len(result) >= 5`

### `dbus_body_single_bool(v: bool) -> bytes`
Marshals a single D-Bus `b` boolean body.
- Returns `len(result) == 4`

| v | returns |
| --- | --- |
| false | b"\x00\x00\x00\x00" |
| true | b"\x01\x00\x00\x00" |
