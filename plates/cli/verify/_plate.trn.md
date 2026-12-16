# cli/verify

Self-hosted verification, proof, and build orchestrator (`terrane check`, `terrane prove`,
`terrane emit`, `terrane build`, and `terrane verify`) driving compiler `.wasm` seeds via
`(host wasm.exec ...)` and Z3 via `(host smt.solve ...)` inside capability-confined `cli.wasm`.

## Permissions
- Only: `alloc, fs, smt, wasm`

## Limits
- Wasm size: <= 256 KB
- Memory: <= 32 MB
- Fuel: <= 50,000,000
