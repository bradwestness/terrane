# cli/oci/ref_codec

OCI registry reference parser (`[oci://|http://|https://]<registry>/<repo>[:<tag>|@<digest>]`)
with loopback scheme detection and strict validation.

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `parse_oci_ref(raw: bytes) -> bytes`

Parses and validates an OCI Plate reference string. Returns `[0][u32le scheme][u32le registry][u32le repository][u32le reference]` on success or `[1][err_msg]` on error.

- Given `len(raw) <= 4096`
- Returns `len(result) >= 1`
