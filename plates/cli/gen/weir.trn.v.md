# cli/gen/weir

Mermaid-to-Terrane **Weir Topology Generator** (`terrane gen weir`, `Only: alloc`). Extracts a
Mermaid `flowchart` (`LR`/`TD`/`TB`/`RL`/`BT`) from a human-authored `.trn.v.md` or `.md` spec,
parses Weir node shapes (`(["Signal"])`, `{"Valve [damped]"}`, `[("Stock [min..max]")]`,
`["Sink"]`, `[["DLQ"]]`) and edge kinds (`-->` flow, `-.->` feedback, `==>` DLQ), validates
structural invariants and `## Permissions` capability ceilings, and emits a deterministic,
Z3-verifiable Weir Plate bundle (`_plate.trn.v.md`, `topology.{trn.v.md,.trn}`,
`stocks.{trn.v.md,.trn}`, and BLAKE3 `gen.lock`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 8
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `generate_weir_plate_bundle(src: bytes, plate_name: bytes) -> bytes`

Parses a Mermaid Weir topology from `src`, validates structural safety (entry signal, DLQ sink,
no dangling edges, mandatory `==>` DLQ fallback on every valve, terminal sinks, valid stock
bounds, full reachability, no undamped feedback cycles, and monotonic `## Permissions` capability
ceilings), and returns a File Bundle TLV (`[0x00][u32 count]([u32 plen][path][u32 blen][body])*`)
or structured error (`[0x01]<reason>`).

- Returns `len(result) >= 1`

| src | plate_name | returns |
| --- | --- | --- |
| "" | "demo" | "\x01missing mermaid flowchart block" |
| "flowchart LR\n" | "" | "\x01invalid plate name" |
