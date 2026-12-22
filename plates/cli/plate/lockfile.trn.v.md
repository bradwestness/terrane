# cli/plate/lockfile

Deterministic `terrane.lock` dependency lockfile parser, lookup helper, canonical TOML encoder,
and `.terrane/vendor/` path resolver for external Plates and polyglot `.wasm` Components fetched
via `terrane fetch`.

## Permissions
- Only: `alloc, fs`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/fs` (allow: `alloc, fs`)

## Limits
- Wasm size: <= 24 KB
- Memory: <= 512 KB
- Fuel: <= 1,000,000
- Overflow: checked

## Behavior

### `is_remote_source(src: bytes) -> bool`

Returns `true` iff `src` starts with `"https://"`, `"http://"`, or `"oci://"`.

| src | returns |
| --- | --- |
| "oci://ghcr.io/acme/math:1.0.0" | true |
| "https://example.com/lib.wasm" | true |
| "http://127.0.0.1:8080/a.tar" | true |
| "wasm/local.wasm" | false |
| "" | false |

### `vendor_plate_dir(plate_name: bytes) -> bytes`

Returns the canonical workspace vendor directory path `".terrane/vendor/plates/" + plate_name`.

| plate_name | returns |
| --- | --- |
| "acme/math" | ".terrane/vendor/plates/acme/math" |

### `vendor_wasm_path(plate_name: bytes, alias: bytes) -> bytes`

Returns the canonical workspace vendor path `".terrane/vendor/wasm/" + plate_name + "/" + alias + ".wasm"`.

| plate_name | alias | returns |
| --- | --- | --- |
| "app" | "calc" | ".terrane/vendor/wasm/app/calc.wasm" |

### `format_allow_mask(mask: int) -> bytes`

Formats a Terrane capability bitmask (`-1` -> `"*"`, `0` -> `"pure"`, bitmask `1..=8191` ->
canonical comma-separated capability names).

| mask | returns |
| --- | --- |
| -1 | "*" |
| 0 | "pure" |
| 1 | "alloc" |
| 35 | "alloc, io, fs" |

### `read_workspace_lockfile() -> bytes`

Reads `terrane.lock` from the current directory (falling back to `../terrane.lock` and
`../../terrane.lock`), or returns empty bytes if no lockfile is present.

### `lookup_lock_field(lock_src: bytes, kind: bytes, name: bytes, key: bytes) -> bytes`

Finds the `[[dep]]` stanza in `lock_src` matching `(kind, name)` and returns the unquoted UTF-8
value for `key` (`"source"`, `"blake3"`, `"allow"`, `"install_path"`), or empty bytes when absent.

### `lookup_lock_hash(lock_src: bytes, kind: bytes, name: bytes) -> bytes`

Returns the pinned `blake3` hex digest for `(kind, name)` in `lock_src`, or empty bytes if absent.

### `encode_lockfile(entries_tlv: bytes) -> bytes`

Decodes TLV-framed dependency records
`[u32 count]([u32 kind][u32 name][u32 source][u32 blake3][u32 allow][u32 install_path])*`,
sorts and deduplicates them lexicographically by `(kind, name)`, and encodes a deterministic
`version = 1` `terrane.lock` TOML document.
