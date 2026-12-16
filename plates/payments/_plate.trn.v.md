# payments

Pluggable payment gateway interface (`payments/gateway`) and deterministic in-memory
implementation (`payments/stub_gateway`) demonstrating spec-only `## Interface` contracts
and compile-time dependency injection (`## Bindings`).

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 16 KB
- Fuel: <= 100,000
- Overflow: checked
