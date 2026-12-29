# site_builder/presets

Pure-Terrane generator for the Interactive Workbench's `presets.json`, reading real `.trn.v.md`
specs and `.trn` modules directly from `examples/snippets/` and `plates/compiler/` via
`std/fs/file`.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 20,000,000
- Overflow: checked

## Behavior

### `build_presets_json() -> bytes`

Reads all 8 Interactive Workbench preset specifications and modules from the repository and
returns a formatted RFC 8259 JSON object mapping preset keys to spec/source/buggySource/runner
metadata.

- Returns `len(result) >= 2`
