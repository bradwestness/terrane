# ext/pave/client

Z3-verified Terrane WebAssembly HATEOAS client (`Only: alloc, dom`) replacing third-party JS
libraries for declarative `pave-get`, `pave-post`, `pave-put`, `pave-patch`, `pave-delete`,
`pave-target`, `pave-swap`, `pave-trigger`, `pave-push-url`, and `pave-swap-oob` HTML-over-the-wire
partial swaps.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/browser` (allow: `alloc, dom`)

## Limits
- Wasm size: <= 20 KB
- Memory: <= 256 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `mount() -> unit`

Registers delegated click, form-submit, input, and change HATEOAS listeners on `document` using
first-class capturing closures over `ext/browser/dom`.

### `dispatch_packet(pkt: bytes) -> unit`

Parses a 7-line Pave HATEOAS action packet (`method`, `url`, `target`, `swap`, `push_url`, `body`,
`event`), appends query parameters for `GET` requests, executes `dom::fetch`, and swaps the
server-rendered HTML partial into `target` on `2xx`/`3xx` responses.
