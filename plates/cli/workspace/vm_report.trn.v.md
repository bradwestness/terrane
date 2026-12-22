# cli/workspace/vm_report

Pure `verifiedmark-report/0.5` JSON serializer for `terrane verify --json` (single-file,
directory, and parse-error reports) with canonical stage normalization, counterexample witness encoding,
vacuity/unchecked telemetry, and Core 0.5 per-subject federation `evidence[]` serialization.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `format_verifiedmark_report_json(req_tlv: bytes) -> bytes`

Formats a binary verification report TLV into a canonical `verifiedmark-report/0.5` JSON document
(including optional `digests` and Core §10.4 `evidence[]` records).
A falsified fuzz property is a `scenario` failure with a `fuzz` witness.
The witness identifies the unsigned replay seed and the concrete input values.

- Given `len(req_tlv) <= 16777216`
- Returns `len(result) >= 2`
