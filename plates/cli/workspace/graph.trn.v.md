# cli/workspace/graph

Self-hosted BLAKE3 content-addressed semantic graph engine: computes deterministic 16-hex-char
BLAKE3-256 function node hashes (`graph_node_hash`), module-level Merkle root hashes, reverse
caller adjacency lists, and transitive reverse-caller invalidation sets (`graph_analyze`).

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `graph_node_hash(canonical_fn: bytes) -> bytes`

Computes the 16-byte lowercase hexadecimal BLAKE3-256 content hash of a canonical Terrane function IR string.

- Returns `len(result) == 16`

| canonical_fn | returns |
| --- | --- |
| "" | "af1349b9f5f9a1a6" |
| "abc" | "6437b3ac38465133" |

### `graph_analyze(req_tlv: bytes) -> bytes`

Computes the deterministic 16-hex-char BLAKE3 module `root_hash`, sorted reverse `callers` for every node, and transitive reverse-caller `invalidated` set for the provided seed nodes, returning `[0, u32-str root_hash, u32 node_count, ..., u32 inv_count, ...]` or `[1, utf8_error...]`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 1`

#### Case "empty module graph computes deterministic root hash"
- req_tlv: b"\x04\x00\x00\x00demo\x00\x00\x00\x00\x00\x00\x00\x00"
- returns: b"\x00\x10\x00\x00\x00811717648744df4f\x00\x00\x00\x00\x00\x00\x00\x00"
