# cli/workspace/vm_report

Pure `verifiedmark-report/0.2` JSON serializer for `terrane verify --json` (single-file,
directory, and parse-error reports) with canonical stage normalization and counterexample witness encoding.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `format_verifiedmark_report_json(req_tlv: bytes) -> bytes`

Formats a binary verification report TLV into a canonical `verifiedmark-report/0.2` JSON document.
A falsified fuzz property is a `scenario` failure with a `fuzz` witness.
The witness identifies the unsigned replay seed and the concrete input values.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 2`
