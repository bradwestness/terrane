# greeter

Minimal capability-confined executable Plate demonstrating convention `main.trn.md`
entrypoints (`terrane run`, `terrane run -- Alice`, `terrane build`).

## Permissions
- Only: `alloc, io`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 4 KB
- Fuel: <= 10,000
- Overflow: checked
