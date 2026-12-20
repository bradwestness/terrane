# tools/common/trno

Content-addressed `.trno` binary object format, BLAKE3 cache key derivation (`trno_module_key`,
`trno_artifact_key`, `trno_proof_key`), validated `.terrane/cache/` path construction, and
fail-closed artifact encode/decode helpers for per-Plate incremental compilation and proof caching.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `is_hex64(s: bytes) -> bool`

Returns `true` iff `s` is exactly 64 lowercase hexadecimal ASCII bytes (`0-9`, `a-f`).

| s | returns |
| --- | --- |
| "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | true |
| "AF1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | false |
| "short" | false |
| "" | false |

### `trno_module_key(ns: bytes, spec_src: bytes, mod_src: bytes) -> bytes`

Derives a 64-byte lowercase hexadecimal BLAKE3 key over `("terrane-trno-mod-v1", ns, spec_src, mod_src)` for caching per-module `.trno` objects.

- Returns `len(result) == 64`

### `trno_artifact_key(target_triple: bytes, fmt_tag: bytes, compiler_ver: bytes, linked_src: bytes) -> bytes`

Derives a 64-byte lowercase hexadecimal BLAKE3 key over `("terrane-trno-art-v1", target_triple, fmt_tag, compiler_ver, linked_src)` for caching compiled target artifacts.

- Returns `len(result) == 64`

### `trno_proof_key(smt_script: bytes) -> bytes`

Derives a 64-byte lowercase hexadecimal BLAKE3 key over `("terrane-z3-v1", smt_script)` for caching persistent Z3 `unsat` proof verdicts.

- Returns `len(result) == 64`

### `trno_cache_path(subdir: bytes, key_hex: bytes, ext: bytes) -> bytes`

Builds `.terrane/cache/<subdir>/<key_hex><ext>` when `subdir` is a safe non-empty ASCII identifier (`1..=32` bytes), `key_hex` is a 64-hex digest, and `ext` is `<= 16` bytes without path separators; returns `""` otherwise.

- Returns `len(result) >= 0`

| subdir | key_hex | ext | returns |
| --- | --- | --- | --- |
| "trno" | "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | ".trno" | ".terrane/cache/trno/af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262.trno" |
| "proofs" | "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | ".ok" | ".terrane/cache/proofs/af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262.ok" |
| "../evil" | "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | ".trno" | "" |
| "trno" | "badkey" | ".trno" | "" |

### `encode_trno_artifact(key_hex: bytes, target_triple: bytes, payload: bytes) -> bytes`

Encodes a `TRNO v1` compiled-artifact envelope (`"TRNO"`, `u32_le(1)`, `kind=2`, 64-byte `key_hex`, length-prefixed `target_triple`, length-prefixed `payload`). Returns `""` if `key_hex` is not 64-hex or `len(target_triple) > 128`.

- Returns `len(result) >= 0`

| key_hex | target_triple | payload | returns |
| --- | --- | --- | --- |
| "bad" | "wasm32" | "abc" | "" |

### `decode_trno_artifact(blob: bytes, expected_key: bytes, expected_target: bytes) -> bytes`

Validates a `TRNO v1` compiled-artifact envelope (`magic == "TRNO"`, `version == 1`, `kind == 2`, exact key match, exact target triple match, and exact payload length with no trailing bytes) and returns the decoded payload bytes, or `""` on any mismatch or corruption.

- Returns `len(result) >= 0`

| blob | expected_key | expected_target | returns |
| --- | --- | --- | --- |
| "" | "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | "wasm32" | "" |
| "CORRUPT" | "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262" | "wasm32" | "" |

### `roundtrip_trno_artifact_ok(target_triple: bytes, fmt_tag: bytes, ver: bytes, src: bytes, payload: bytes) -> bool`

Encodes `payload` under `trno_artifact_key(target_triple, fmt_tag, ver, src)` and verifies that `decode_trno_artifact` recovers exact `payload` while rejecting tampered key or target.

| target_triple | fmt_tag | ver | src | payload | returns |
| --- | --- | --- | --- | --- | --- |
| "x86_64-unknown-linux-gnu" | "native" | "0.6.0" | "(module demo)" | b"\x7fELF\x02\x01\x01" | true |
| "wasm32" | "wasm" | "0.6.0" | "(module a)" | b"\x00asm\x01\x00\x00\x00" | true |
