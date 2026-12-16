# cli/verify/driver

Self-hosted end-to-end verification, proof, and compilation driver for `cli.wasm`.
Composes embedded compiler seeds (`seed/*.wasm`) via `(host wasm.exec ...)` and Z3 proof
verification via `(host smt.solve ...)`, reusing a single lex+parse AST across static
checking, contract overlay, SMT VC generation, and WebAssembly emission.

## Dependencies
- `std` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `run_verify_pipeline(req_tlv: bytes) -> bytes`

Executes the complete 8-pass self-hosted verification pipeline (`spec_parser`, `plate_linker`,
`sexpr_lexer`, `sexpr_parser`, `ir_checker`, `orchestrator`, `smt_vcgen` + `(host smt.solve)`,
and `wasm_emit`) from a versioned TLV request over virtual `seed/*.wasm` files. Returns
`[0][verdict + metrics + json + wasm TLV]` on completion or `[1][utf8 error]` on fatal error.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

| req_tlv | returns |
| --- | --- |
| b"" | b"\x01verify_pipeline: truncated request" |
| b"\x02" | b"\x01verify_pipeline: unsupported protocol version" |

### `run_compile_verify(req_tlv: bytes) -> bytes`

Executes the unified check, optional spec-invariant expansion and contract overlay (`spec_verify`),
optional Z3 proof gate (`smt_vcgen` + `(host smt.solve)`), and optional export-filtered Wasm
emission (`wasm_emit` + `plate_linker::filter_wasm_exports`) over virtual `seed/*.wasm` files.
Returns `[0][outcome + telemetry + diagnostics + smt + wasm TLV]` on completion or `[1][utf8 error]` on fatal error.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 1`

| req_tlv | returns |
| --- | --- |
| b"" | b"\x01compile_verify: truncated request" |
| b"\x02" | b"\x01compile_verify: unsupported protocol version" |
