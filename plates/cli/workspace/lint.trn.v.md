# cli/workspace/lint

Self-hosted portable VerifiedMark specification linter (`terrane lint`), walking mounted file and
directory targets via `std/fs/file`, running `compiler/spec_parser::lint_spec_md` in Core (`v0.2`)
or WebAssembly Profile (`verifiedmark-wasm/0.2`) mode, mapping status codes via
`cli/spec/hydrate_meta::spec_err_msg`, and formatting deterministic text or JSON reports.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std` (allow: `alloc, fs`)
- `compiler` (allow: `alloc`)
- `cli/spec` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `lint_specs(req_tlv: bytes) -> bytes`

Executes a VerifiedMark lint request `[u8 core_only, u8 json, u32 root_count, (u8 is_dir, u32 mount_prefix, u32 display_label)...]` over confined filesystem mounts. Returns `[0, output_bytes...]` when all discovered specs pass, `[1, output_bytes...]` when one or more specs fail lint checks, or `[2, utf8_error...]` when the request is malformed or no specs are found.

- Given `len(req_tlv) <= 1048576`
- Returns `len(result) >= 1`

#### Case "empty request returns usage error"
- req_tlv: b""
- returns: b"\x02lint_specs: truncated request"

#### Case "zero targets returns no-files error"
- req_tlv: b"\x00\x00\x00\x00\x00\x00"
- returns: b"\x02no VerifiedMark Markdown files found under target path(s)"
