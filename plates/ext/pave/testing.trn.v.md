# ext/pave/testing

Zero-socket, pure-memory in-process HTTP controller test harness for `ext/http/app::AppHandler`
(`Only: alloc, async, clock, fs, io, net, rng`). Invokes handlers directly against synthetic HTTP/1.1
request buffers and parses response status, headers, and body without binding TCP ports or spawning
subprocesses.

## Permissions
- Only: `alloc, async, clock, fs, io, net, rng`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc, net`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Guidance
- Exercise `ext/http/app::AppHandler` closures directly in memory with zero TCP sockets (`test_get`, `test_post_form`, `test_pave_get`, `test_pave_post`, `test_resp_header`, `test_resp_contains`) inside `tests/*_suite.trn.v.md`.

## Behavior

### `test_request(handler: ext/http/app::AppHandler, method: bytes, target: bytes, headers: bytes, body: bytes) -> TestResponse`

Constructs an HTTP/1.1 request in memory, invokes `handler(req, res)` directly in-process over a
256 KiB scratch response buffer, and parses the emitted HTTP/1.1 response into `TestResponse
{ status, headers, body, raw }`.

- Unchecked: `invokes AppHandler closure in-process over synthetic HTTP/1.1 buffers`

### `test_get(handler: ext/http/app::AppHandler, target: bytes) -> TestResponse`

Convenience wrapper issuing an in-process `GET <target>` request to `handler`.

- Unchecked: `delegates GET request to test_request`

### `test_post_form(handler: ext/http/app::AppHandler, target: bytes, form_body: bytes) -> TestResponse`

Convenience wrapper issuing an in-process `POST <target>` with `Content-Type:
application/x-www-form-urlencoded` to `handler`.

- Unchecked: `delegates form POST request to test_request`

### `test_pave_get(handler: ext/http/app::AppHandler, target: bytes) -> TestResponse`

Convenience wrapper issuing an in-process Pave HATEOAS `GET <target>` carrying `Pave-Request: true`.

- Unchecked: `delegates Pave GET request to test_request`

### `test_pave_post(handler: ext/http/app::AppHandler, target: bytes, form_body: bytes) -> TestResponse`

Convenience wrapper issuing an in-process Pave HATEOAS `POST <target>` carrying `Pave-Request: true`
and `Content-Type: application/x-www-form-urlencoded`.

- Unchecked: `delegates Pave POST request to test_request`

### `test_resp_header(r: TestResponse, name: bytes) -> bytes`

Performs a case-insensitive header lookup on `r.headers`, returning the trimmed value or empty
bytes if absent.

- Unchecked: `searches normalized TestResponse headers case-insensitively`

### `test_resp_contains(r: TestResponse, needle: bytes) -> bool`

Returns `true` iff `needle` occurs as a byte substring in `r.body`.

- Returns `len(needle) > 0 or result == true`
- Returns `len(needle) <= len(r.body) or result == false`
