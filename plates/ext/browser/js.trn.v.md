# ext/browser/js

Typed, Z3-verified JavaScript handle micro-kernel bindings (`Only: alloc, dom`) over the 17
generic `js.*` WebAssembly host imports (`js.str`, `js.bytes`, `js.num`, `js.obj`, `js.arr`,
`js.to_str`, `js.to_bytes`, `js.to_i64`, `js.to_bool`, `js.get`, `js.set`, `js.get_idx`,
`js.push`, `js.call`, `js.new`, `js.fn`, `js.drop`).

Handles are `int` indices into the per-instance JS handle table (`0 = null/undefined`,
`1 = globalThis`, `2 = document`, `3 = window`, `4 = navigator`, `5 = location`, `6 = history`,
`7 = console`, `8 = opts.js` capability map, `9 = true`, `10 = false`, `11 = last_err`,
`12 = instance state`, `>= 16` dynamically allocated with free-list reuse via `drop`).

## Permissions
- Only: `alloc, dom`

## Constants
- `JS_NULL = 0`
- `JS_GLOBAL = 1`
- `JS_DOC = 2`
- `JS_WIN = 3`
- `JS_NAV = 4`
- `JS_LOC = 5`
- `JS_HIST = 6`
- `JS_CONS = 7`
- `JS_CAPS = 8`
- `JS_TRUE = 9`
- `JS_FALSE = 10`
- `JS_LAST_ERR = 11`
- `JS_STATE = 12`

## Limits
- Wasm size: <= 16 KB
- Memory: <= 256 KB
- Fuel: <= 250,000
- Overflow: checked

## Guidance
- Low-level JS handle microkernel (`str`, `obj`, `arr`, `get`, `set`, `call0..6`, `then_ok_drop`, `on_event`). Pair every returned handle with `drop(h)` (or `to_str_drop` / `to_i64_drop` / `then_ok_drop`) to prevent handle leaks.

## Behavior

### `str(s: bytes) -> int`
Boxes UTF-8 `s` as a JS string handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `bytes_u8(b: bytes) -> int`
Boxes raw binary `b` directly as a JS `Uint8Array` handle (zero base64).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `num(v: int) -> int`
Boxes integer `v` as a JS `Number` handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `from_bool(v: bool) -> int`
Returns pre-seeded `JS_TRUE` (`9`) or `JS_FALSE` (`10`) without allocating a handle.
- Returns `result == 9 or result == 10`

| v | returns |
| --- | --- |
| true | 9 |
| false | 10 |

### `obj() -> int`
Creates a fresh empty JS `{}` object handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `arr() -> int`
Creates a fresh empty JS `[]` array handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_str(h: int) -> bytes`
Converts JS handle `h` to UTF-8 `bytes` (`""` for null/undefined).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_bytes(h: int) -> bytes`
Copies a JS `Uint8Array`, `ArrayBuffer`, or `ArrayBufferView` directly into Wasm linear memory
as raw `bytes` (zero base64).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_i64(h: int) -> int`
Converts JS handle `h` to a truncated 64-bit integer (`0` for NaN/null).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_bool(h: int) -> bool`
Returns the JavaScript truthiness of handle `h`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `is_null(h: int) -> bool`
Returns `true` iff handle `h` represents JS `null`/`undefined` (`h == 0`).
- Returns `result == (h == 0)`

| h | returns |
| --- | --- |
| 0 | true |
| 1 | false |
| 16 | false |

### `is_err(h: int) -> bool`
Returns `true` iff handle `h` indicates a caught synchronous JS exception (`h < 0`).
- Returns `result == (h < 0)`

| h | returns |
| --- | --- |
| -1 | true |
| 0 | false |
| 16 | false |

### `last_err() -> bytes`
Returns the message of the last synchronous JS exception caught by `call` or `new_obj`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `get(obj: int, key: bytes) -> int`
Reads property `obj[key]` safely (`0` when `obj` or property is null/undefined).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `set(obj: int, key: bytes, val: int) -> unit`
Assigns `obj[key] = val` safely when `obj` is non-null.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `get_idx(obj: int, idx: int) -> int`
Reads indexed element `obj[idx]` safely (`0` when null/undefined).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `push(arr: int, val: int) -> unit`
Appends `val` to JS array handle `arr`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call(obj: int, method: bytes, args_arr: int) -> int`
Invokes `obj[method](...args)` (or `obj(...args)` when `method` is empty; empty args when
`args_arr == 0`), catching synchronous JS exceptions and returning `-1`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `new_obj(ctor: int, args_arr: int) -> int`
Invokes `new ctor(...args)` (empty args when `args_arr == 0`), catching synchronous JS exceptions
and returning `-1`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `fn_wrap(cb: JsHandler) -> int`
Wraps Terrane closure `cb(arg0, arg1) -> ret_handle` as a live JS function handle; argument
handles are auto-dropped on return, and any returned dynamic handle is unboxed and auto-dropped.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `drop(h: int) -> unit`
Reclaims dynamic handle `h >= 16` into the JS handle free-list (no-op for pre-seeded handles).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call0(obj: int, method: bytes) -> int`
Calls zero-argument method `obj[method]()` without allocating an argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call1(obj: int, method: bytes, a0: int) -> int`
Calls one-argument method `obj[method](a0)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call2(obj: int, method: bytes, a0: int, a1: int) -> int`
Calls two-argument method `obj[method](a0, a1)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call3(obj: int, method: bytes, a0: int, a1: int, a2: int) -> int`
Calls three-argument method `obj[method](a0, a1, a2)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `new0(ctor: int) -> int`
Constructs `new ctor()` without allocating an argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `new1(ctor: int, a0: int) -> int`
Constructs `new ctor(a0)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `new2(ctor: int, a0: int, a1: int) -> int`
Constructs `new ctor(a0, a1)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `set_str(obj: int, key: bytes, s: bytes) -> unit`
Sets `obj[key] = s` and drops the temporary JS string handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `set_bool(obj: int, key: bytes, v: bool) -> unit`
Sets `obj[key] = v` using pre-seeded boolean handles.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `get_str(obj: int, key: bytes) -> bytes`
Reads `obj[key]` as UTF-8 `bytes` and drops the temporary handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `get_i64(obj: int, key: bytes) -> int`
Reads `obj[key]` as a truncated integer and drops the temporary handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `get_bool(obj: int, key: bytes) -> bool`
Reads `obj[key]` as a boolean and drops the temporary handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `has_prop(obj: int, key: bytes) -> bool`
Returns `true` iff `obj[key]` is neither `null` nor `undefined` and drops the temporary handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call1_str(obj: int, method: bytes, s0: bytes) -> int`
Calls `obj[method](s0)` with a boxed JS string argument and drops the temporary handles.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call2_str(obj: int, method: bytes, s0: bytes, s1: bytes) -> int`
Calls `obj[method](s0, s1)` with two boxed JS string arguments and drops the temporary handles.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `then_cb(promise: int, on_ok: JsHandler, on_err: JsHandler) -> int`
Attaches fulfillment and rejection Terrane closures to JS Promise `promise`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `then_ok(promise: int, on_ok: JsHandler) -> int`
Attaches fulfillment Terrane closure `on_ok` to JS Promise `promise`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `on_event(target: int, ev: bytes, cb: JsHandler) -> unit`
Attaches Terrane closure `cb` via `target.addEventListener(ev, fn)`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_str_drop(h: int) -> bytes`
Converts handle `h` to UTF-8 `bytes` and drops `h`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_bytes_drop(h: int) -> bytes`
Copies binary handle `h` to raw `bytes` and drops `h`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_i64_drop(h: int) -> int`
Converts handle `h` to `int` and drops `h`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `to_bool_drop(h: int) -> bool`
Converts handle `h` to `bool` and drops `h`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call4(obj: int, method: bytes, a0: int, a1: int, a2: int, a3: int) -> int`
Calls four-argument method `obj[method](a0, a1, a2, a3)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call5(obj: int, method: bytes, a0: int, a1: int, a2: int, a3: int, a4: int) -> int`
Calls five-argument method `obj[method](a0, a1, a2, a3, a4)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `call6(obj: int, method: bytes, a0: int, a1: int, a2: int, a3: int, a4: int, a5: int) -> int`
Calls six-argument method `obj[method](a0, a1, a2, a3, a4, a5)` and drops the temporary argument array.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `set_num(obj: int, key: bytes, v: int) -> unit`
Sets `obj[key] = v` and drops the temporary JS number handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `num_str(s: bytes) -> int`
Parses decimal/numeric string `s` via `Number(s)` into a JS `Number` handle (useful for fractional values such as `"0.5"` or `"6.283185"`).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `set_num_str(obj: int, key: bytes, s: bytes) -> unit`
Sets `obj[key] = Number(s)` and drops the temporary JS number handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `json_parse(s: bytes) -> int`
Parses UTF-8 JSON string `s` via `JSON.parse(s)` and returns the resulting JS handle (`-1` on syntax error).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `json_stringify(h: int) -> bytes`
Serializes JS handle `h` via `JSON.stringify(h)` into UTF-8 `bytes` (`""` on error).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `query_el(sel: bytes) -> int`
Returns `document.querySelector(sel)` handle (`0` when not found).
- Unchecked: `browser JS handle micro-kernel host FFI`

### `then_ok_drop(promise: int, on_ok: JsHandler) -> unit`
Attaches fulfillment closure `on_ok` to `promise` and drops both `promise` and the returned chained Promise handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `then_cb_drop(promise: int, on_ok: JsHandler, on_err: JsHandler) -> unit`
Attaches fulfillment and rejection closures to `promise` and drops both `promise` and the returned chained Promise handle.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `off_event(target: int, ev: bytes, fn_h: int) -> unit`
Detaches JS listener handle `fn_h` via `target.removeEventListener(ev, fn_h)`.
- Unchecked: `browser JS handle micro-kernel host FFI`

### `retain(h: int) -> int`
Duplicates a live JS handle into a new owned handle slot so it outlives an auto-dropped callback parameter.
- Unchecked: `browser JS handle micro-kernel host FFI`
