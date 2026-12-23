# tools/plate_link/client_build

Automatic compile-time builder for Plate `client/<name>.trn.v.md` browser WebAssembly modules.
Compiles every `client/*.trn.v.md` spec under a Plate into `<plate>/.trn/build/client/<name>.wasm`
(with `.terrane/cache/artifacts` incremental caching) and emits the immutable, strict-CSP
`WebAssembly.instantiateStreaming` ES boot module `<plate>/.trn/build/client/terrane.boot.mjs`
so `cli/plate/assets_synth` and Pave `@wasm(...)` views embed content-fingerprinted browser Wasm
with zero checked-in binary artifacts and zero inline `<script>` ceremony.

## Permissions
- Only: `alloc, io, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `tools/common` (allow: `alloc, io, fs`)
- `tools/plate_link/build` (allow: `alloc, io, fs`)

## Limits
- Overflow: checked

## Behavior

### `is_client_spec_path(spec_path: bytes) -> bool`

Returns `true` iff `spec_path` lies inside a Plate `client/` browser-module directory.

| spec_path | returns |
| --- | --- |
| "examples/skypulse/client/app.trn.v.md" | true |
| "client/app.trn.v.md" | true |
| "examples/skypulse/main.trn.v.md" | false |

### `find_plate_dir_for_spec(spec_path: bytes) -> bytes`

Walks upward from `spec_path` to find the nearest enclosing Plate directory containing
`_plate.trn.v.md`, or returns empty bytes if none exists.

- Unchecked: `filesystem traversal for enclosing _plate.trn.v.md`

### `resolve_plate_dir_for_target(target: bytes) -> bytes`

Resolves a Plate CLI target (`.` / directory path / logical name under `plates/` or `examples/`)
to its filesystem directory containing `_plate.trn.v.md`, or returns empty bytes.

- Unchecked: `filesystem lookup for Plate target directory`

### `ensure_plate_clients(plate_dir: bytes, use_cache: bool) -> bool`

Auto-compiles all `client/<name>.trn.v.md` browser modules under `plate_dir` into
`<plate_dir>/.trn/build/client/<name>.wasm` and writes `terrane.boot.mjs`, returning `true` on
success (or when no `client/` modules exist).

- Unchecked: `compiler pipeline and filesystem artifact emission`
