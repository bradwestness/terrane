# skypulse/client/app

Unified browser Terrane WebAssembly controller (`examples/skypulse/client/app.trn.v.md`,
auto-compiled & fingerprinted during `terrane build` and mounted via `@wasm('app', ...)` with
`Only: alloc, dom`) driving SkyPulse's interactive client experience without hand-written inline
JavaScript event-listener glue:
- Live SVG velocity sparkline + pointer hover scrubbing via shared pure-Terrane `skypulse/radar`
- Live SSE `series`, `terms`, `open`, and `error` subscriptions on Pave's shared `EventSource`
- Topbar Pause toggle synchronized with Pave's declarative `[pave-sse]` swaps
- Bidirectional JS ↔ Terrane closure interop with Three.js (`wordcloud3d.js`): pushes normalized
  3D word-cloud layouts (`dom::js_call`) and registers a capturing Terrane closure (`dom::js_call_cb`)
  so clicking any orbiting 3D word fetches and swaps `#spotlight-panel` directly from Terrane Wasm.

## Permissions
- Only: `alloc, dom`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/browser` (allow: `alloc, dom`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 256 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `push_terms(terms_csv: bytes) -> int`

Parses up to 16 comma-separated `term:count` pairs from `terms_csv`, normalizes weights (`20..100`)
and color tiers (`0..2`), sends `term|weight|tier|count\n` rows to JS via
`dom::js_call("renderWordCloud3D", ...)`, and returns the number of plotted terms (`0..=16`).

- Returns `result >= 0 and result <= 16`
- Unchecked: `browser DOM JS interop pushing rendered word-cloud rows`

### `mount() -> unit`

Attaches SSE listeners (`series`, `terms`, `open`, `error`), `#radar-wrap` pointer hover scrubbing,
`#pause-btn` toggle, and the Three.js 3D word-cloud capturing closure callback (`bindWordCloud3D`).

- Unchecked: `example application I/O or stateful demo handler`
