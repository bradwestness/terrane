# cli/oci/tar

Deterministic POSIX USTAR `.tar` bundler and hardened extractor for Terrane OCI Plate artifacts
(`application/vnd.terrane.plate.v1+tar`).

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)

## Limits
- Overflow: checked

## Behavior

### `validate_rel_path(rel: bytes) -> bool`

Returns `true` iff `rel` is a safe relative POSIX path inside a Plate archive (non-empty, no leading or trailing `/`, no `\`, NUL, or `:`, and no empty, `.`, or `..` segments).

- Given `len(rel) <= 4096`

| rel | returns |
| --- | --- |
| "_plate.trn.v.md" | true |
| ".trn/main.trn" | true |
| "sub/dir/mod.trn.v.md" | true |
| "" | false |
| "/etc/passwd" | false |
| "../escape.trn" | false |
| "a/../b.trn" | false |
| "a/./b.trn" | false |
| "a//b.trn" | false |
| "a\\b.trn" | false |
| "C:foo.trn" | false |
| "dir/" | false |

### `encode_ustar(files_tlv: bytes) -> bytes`

Encodes TLV-framed sorted `(path, data)` pairs (`[u32le count]([u32le path_len][path][u32le data_len][data])*`) into a deterministic POSIX USTAR archive. Returns `[0][tar_bytes]` on success or `[1][err_msg]` on error.

- Given `len(files_tlv) <= 33554432`
- Returns `len(result) >= 1`

### `pack_plate_tar() -> bytes`

Collects all canonical Plate files (`*.trn.v.md` and `*.trn`, excluding `build/`, `bootstrap/`, `target/`, and dot-directories other than `.trn`) from the mounted filesystem root and encodes them as a deterministic POSIX USTAR archive. Returns `[0][tar_bytes]` on success or `[1][err_msg]` on error.

- Returns `len(result) >= 1`

### `unpack_plate_tar(tar_bytes: bytes) -> bytes`

Validates and extracts a POSIX USTAR `.tar` archive into the mounted filesystem root, rejecting bad lengths, bad checksums, path traversal, symlinks/devices, and oversized payloads. Returns `[0][u32le count]([u32le path_len][path])*` on success or `[1][err_msg]` on error.

- Given `len(tar_bytes) <= 40000000`
- Returns `len(result) >= 1`
