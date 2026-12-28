# cli/oci/image

Self-hosted, Z3-verified `FROM scratch` OCI Image Spec v1.0 & Docker archive builder
composing `std/core/cursor`, `std/alloc/str_buf`, `std/alloc/sha256`, and `std/compress/gzip`.
Produces bit-exact deterministic rootfs layers (static ELF64 binary at `/usr/local/bin/<app>`
mode `0755`, non-root `/etc/passwd` + `/etc/group` UID/GID `65532`, `/tmp` mode `01777`, and
optional `/etc/ssl/certs/ca-certificates.crt`), OCI image config/manifest/index JSON, and
dual-compatible OCI Image Layout + Docker `manifest.json` `.tar` archives.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 32 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `oci_sanitize_app_name(raw: bytes) -> bytes`

Sanitizes a Plate or app slug into a valid lowercase OCI repository/binary segment
(`[a-z0-9._-]`, falling back to `"app"` when empty, max 64 bytes).

- Given `len(raw) <= 256`
- Returns `1 <= len(result) <= 64`

| raw | returns |
| --- | --- |
| "Hello_API" | "hello_api" |
| "my-app/v2" | "my-app-v2" |
| "" | "app" |
| "!!!" | "app" |

### `oci_build_scratch_layer(app_name: bytes, elf_bin: bytes, ca_certs: bytes) -> bytes`

Builds a deterministic uncompressed POSIX USTAR rootfs layer containing `usr/local/bin/<app>`
(`0755`), `etc/passwd` (`0644`), `etc/group` (`0644`), `tmp/` (`01777`), and optional
`etc/ssl/certs/ca-certificates.crt` (`0644`).

- Given `len(app_name) <= 128 and len(elf_bin) <= 33554432 and len(ca_certs) <= 4194304`
- Returns `len(result) >= 1024`

### `oci_encode_image_config(app_name: bytes, arch: bytes, port: int, diff_id_hex: bytes) -> bytes`

Encodes a deterministic OCI Image Config v1 JSON document (`os: linux`, `User: 65532:65532`,
`Entrypoint: ["/usr/local/bin/<app>"]`, optional `ExposedPorts`, and `rootfs.diff_ids`).

- Given `len(app_name) <= 128 and len(arch) <= 32 and 0 <= port <= 65535 and len(diff_id_hex) == 64`
- Returns `len(result) >= 64`

### `oci_encode_image_manifest(cfg_hex: bytes, cfg_size: int, layer_hex: bytes, layer_size: int, app_name: bytes, gzipped: bool) -> bytes`

Encodes an OCI Image Manifest v1 JSON document referencing the config and rootfs layer blobs.

- Given `len(cfg_hex) == 64 and 0 <= cfg_size <= 1048576 and len(layer_hex) == 64 and 0 <= layer_size <= 67108864 and len(app_name) <= 128`
- Returns `len(result) >= 64`

### `oci_encode_image_index(amd64_hex: bytes, amd64_size: int, arm64_hex: bytes, arm64_size: int, ref_name: bytes) -> bytes`

Encodes a multi-arch OCI Image Index v1 JSON document referencing `linux/amd64` and
`linux/arm64` image manifests.

- Given `len(amd64_hex) == 64 and 0 <= amd64_size <= 1048576 and len(arm64_hex) == 64 and 0 <= arm64_size <= 1048576 and len(ref_name) <= 256`
- Returns `len(result) >= 64`

### `oci_build_single_arch_parts(app_name: bytes, arch: bytes, port: int, elf_bin: bytes, ca_certs: bytes) -> bytes`

Builds gzipped scratch layer, OCI config JSON, and OCI manifest JSON for one Linux arch.
Returns `[0, u32 cfg_hex, u32 cfg_json, u32 layer_hex, u32 layer_blob, u32 man_hex, u32 man_json]`
or `[1, err_msg]`.

- Given `len(app_name) <= 128 and len(arch) <= 32 and 0 <= port <= 65535 and len(elf_bin) <= 33554432 and len(ca_certs) <= 4194304`
- Returns `len(result) >= 1`

#### Case "empty binary returns error"
- app_name: "demo"
- arch: "amd64"
- port: 8080
- elf_bin: b""
- ca_certs: b""
- returns: b"\x01oci_build_single_arch_parts: empty binary"

### `oci_pack_single_arch_tar(app_name: bytes, tag: bytes, arch: bytes, port: int, elf_bin: bytes, ca_certs: bytes) -> bytes`

Packages a single-arch `FROM scratch` binary into a dual-compatible OCI Image Layout v1.0 +
Docker `docker load` `.tar` archive. Returns `[0, u32 man_hex, u32 tar_bytes]` or `[1, err_msg]`.

- Given `len(app_name) <= 128 and len(tag) <= 128 and len(arch) <= 32 and 0 <= port <= 65535 and len(elf_bin) <= 33554432 and len(ca_certs) <= 4194304`
- Returns `len(result) >= 1`

### `oci_pack_multi_arch_tar(app_name: bytes, tag: bytes, port: int, amd64_bin: bytes, arm64_bin: bytes, ca_certs: bytes) -> bytes`

Packages `linux/amd64` and `linux/arm64` static binaries into a multi-arch OCI Image Layout v1.0
`.tar` archive (`oci-layout` + `index.json` + all 6 blobs). Returns `[0, u32 index_hex, u32 tar_bytes]`
or `[1, err_msg]`.

- Given `len(app_name) <= 128 and len(tag) <= 128 and 0 <= port <= 65535 and len(amd64_bin) <= 33554432 and len(arm64_bin) <= 33554432 and len(ca_certs) <= 4194304`
- Returns `len(result) >= 1`
