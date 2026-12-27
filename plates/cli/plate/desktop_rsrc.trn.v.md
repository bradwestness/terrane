# cli/plate/desktop_rsrc

Pure (`Only: alloc`) desktop icon & PE32+ resource bundler for `terrane bundle` / `terrane install`:
- `default_pave_icon_png(size)` — synthesizes an RFC 2083 RGBA PNG (`32`, `64`, or `128` px) of
  the default Terrane tectonic Pave tile icon using pure-Terrane `std/compress/{deflate,crc32}`.
- `default_pave_icon_ios_png()` — synthesizes an opaque `1024x1024` RGB PNG (`color_type = 2`,
  zero alpha channel, Apple App Store & Xcode `actool` compliant) of the default Terrane tectonic
  Pave tile icon using PNG `Sub`/`Up` scanline filters.
- `default_pave_icon_icns()` — wraps `128x128` (`ic07`) and `64x64` (`icp6`) PNGs into a valid
  Apple `.icns` container for macOS Finder / Dock (`CFBundleIconFile`).
- `default_pave_icon_ico_hidpi()` — builds a Windows `.ico` embedding a crisp `64x64` PNG icon
  (Vista/10/11 HiDPI standard) for Explorer, Taskbar, and PE `.rsrc`.
- `pe_embed_rsrc(pe, ico, manifest_xml)` — appends a valid 3-level `.rsrc` section (`RT_ICON`,
  `RT_GROUP_ICON`, `RT_MANIFEST`) to a PE32+ Windows x86-64 executable without modifying
  `plates/native/x86_64_pe`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/compress` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 8 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Overflow: checked

## Behavior

### `default_pave_icon_png(size: int) -> bytes`

Synthesizes a valid RGBA PNG (`size x size`, clamped to `32`, `64`, or `128`) of the default
Terrane tectonic Pave tile icon with valid `IHDR`, zlib-compressed `IDAT`, `IEND`, and CRC-32
checksums.

- Given `size == 32 or size == 64 or size == 128`
- Returns `64 <= len(result) <= 1048576`

### `default_pave_icon_ios_png() -> bytes`

Synthesizes an opaque `1024x1024` RGB PNG (`color_type = 2`, zero alpha) of the default Terrane
tectonic Pave tile icon (filling outer corners with `#0b1120` obsidian for iOS squircle masking)
for Xcode `Assets.xcassets/AppIcon.appiconset` and Apple App Store validation.

- Returns `64 <= len(result) <= 1048576`

### `default_pave_icon_icns() -> bytes`

Synthesizes a valid Apple `.icns` icon container (`"icns"` header + `ic07` 128x128 PNG + `icp6`
64x64 PNG) for macOS `.app/Contents/Resources/<id>.icns`.

- Returns `len(result) >= 128`

### `default_pave_icon_ico_hidpi() -> bytes`

Synthesizes a valid Windows `.ico` (`ICONDIR` + `ICONDIRENTRY` + `64x64` PNG payload) suitable for
Windows Explorer, Taskbar, and PE32+ `RT_ICON`/`RT_GROUP_ICON` embedding.

- Returns `len(result) >= 86`

### `pe_embed_rsrc(pe: bytes, ico: bytes, manifest_xml: bytes) -> bytes`

Appends a valid PE32+ `.rsrc` resource section embedding `RT_ICON` (type `3`), `RT_GROUP_ICON`
(type `14`), and `RT_MANIFEST` (type `24`) into `pe`, updating `NumberOfSections`,
`SizeOfInitializedData`, `SizeOfImage`, `DataDirectory[2]`, and the section header table. Returns
empty bytes if `pe` is not a valid PE32+ executable with header room for `.rsrc`.

- Given `len(pe) <= 16777216 and len(ico) <= 1048576 and len(manifest_xml) <= 65536`
- Returns `len(result) == 0 or len(result) > len(pe)`
- Unchecked: `appends 3-level PE32+ .rsrc section validated by native PE parser E2E tests`

| pe | ico | manifest_xml | returns |
| --- | --- | --- | --- |
| "not-a-pe" | "" | "" | "" |
