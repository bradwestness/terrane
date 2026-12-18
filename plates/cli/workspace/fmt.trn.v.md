# cli/workspace/fmt

Self-hosted human-readable CLI report formatters (`prove`, `verify <dir>`, `plate verify`,
`check` diagnostics, and `graph`) built on `std/core/cursor` and `std/alloc/str_buf`.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Wasm size: <= 16 KB
- Memory: <= 512 KB
- Fuel: <= 500,000
- Overflow: checked

## Behavior

### `format_check_diagnostics(req_tlv: bytes) -> bytes`

Formats `ir_checker` diagnostics from TLV `[u32 file, u32 cnt, (u32 code, u32 line, u32 col, u32 msg, u32 snippet)*]`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

| req_tlv | returns |
| --- | --- |
| "" | "" |

### `format_prove_report(req_tlv: bytes) -> bytes`

Formats `terrane prove` summary, optional Z3 proof telemetry (pool usage + up to 5 functions), and per-obligation status/witness lines from TLV.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

| req_tlv | returns |
| --- | --- |
| "" | "" |

### `format_verify_dir_report(req_tlv: bytes) -> bytes`

Formats `terrane verify <dir>` (`mode == 0`) or `terrane plate verify` (`mode == 1`) into `[u32 stdout_len][stdout][u32 stderr_len][stderr]`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 8`

### `format_graph_snapshot(req_tlv: bytes) -> bytes`

Formats `terrane graph` semantic snapshot output from TLV `[u32 mod_name, u32 root_hash, u32 ncnt, (u32 hash, u32 name, u32 effs_csv, u32 contracts, u32 callees_debug)*]`.

- Given `len(req_tlv) <= 4194304`
- Returns `len(result) >= 0`

| req_tlv | returns |
| --- | --- |
| "" | "" |
