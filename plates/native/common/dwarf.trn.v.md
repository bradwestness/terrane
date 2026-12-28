# native/common/dwarf

Pure-Terrane, zero-dependency **DWARF v4** debug section builder (`.debug_abbrev`, `.debug_info`,
`.debug_line`) consuming embedded `TRNSYMT1` function tables and `TRNLINE1` source line tables from
`.rodata` so standard tools (`addr2line`, `readelf`, `llvm-symbolizer`, `gdb`, `perf`) and
`terrane symbolize` resolve exact function names and `file:line` locations in native ELF64 binaries.

## Permissions
- Only: `alloc`

## Dependencies
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 20 KB
- Memory: <= 4 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `has_linetab_magic(ro: bytes, line_off: int) -> bool`

Returns `true` iff `ro[line_off..line_off+8]` equals the `"TRNLINE1"` magic header.

| ro | line_off | returns |
| --- | --- | --- |
| b"TRNLINE1\x00\x00\x00\x00\x00\x00\x00\x00" | 0 | true |
| "BADMAGIC12345678" | 0 | false |
| "TRN" | 0 | false |

### `build_dwarf_abbrev() -> bytes`

Returns the canonical 31-byte DWARF v4 `.debug_abbrev` section defining `DW_TAG_compile_unit`
(abbrev `1`) and `DW_TAG_subprogram` (abbrev `2`).

- Returns `len(result) == 31`

### `build_dwarf_info(ro: bytes, text_vaddr: int, clen: int, sym_off: int, line_off: int) -> bytes`

Builds a valid DWARF v4 `.debug_info` compilation unit with `DW_TAG_subprogram` entries for all
functions in `TRNSYMT1` at `ro[sym_off..]` paired with declaration lines from `TRNLINE1` at
`ro[line_off..]`. Returns empty bytes if either table is absent or malformed.

- Given `len(ro) <= 1048576 and 0 <= text_vaddr <= 1000000000000 and 0 <= clen <= 67108864`
- Returns `len(result) >= 0`

| ro | text_vaddr | clen | sym_off | line_off | returns |
| --- | --- | --- | --- | --- | --- |
| "" | 4194424 | 64 | -1 | -1 | "" |
| b"1TMYSNRT\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x10\x00\x00\x00\x20\x00\x00\x00\x04\x00\x00\x00mainTRNLINE1\x01\x00\x00\x00\x05\x00\x00\x00\x00\x00\x00\x00\x07\x00\x00\x00a.trn" | 4194424 | 32 | 0 | 36 | b">\x00\x00\x00\x04\x00\x00\x00\x00\x00\x08\x01terrane\x00a.trn\x00x\x00@\x00\x00\x00\x00\x00 \x00\x00\x00\x00\x00\x00\x00\x02main\x00x\x00@\x00\x00\x00\x00\x00\x10\x00\x00\x00\x01\x07\x00\x00\x00\x00" |

### `build_dwarf_line(ro: bytes, text_vaddr: int, clen: int, line_off: int) -> bytes`

Builds a valid DWARF v4 `.debug_line` line-number program from `TRNLINE1` at `ro[line_off..]`,
mapping each compiled instruction offset to `<module>.trn:line` with `DW_LNE_set_address`,
`DW_LNS_advance_pc`, `DW_LNS_advance_line`, `DW_LNS_copy`, and `DW_LNE_end_sequence`.

- Given `len(ro) <= 1048576 and 0 <= text_vaddr <= 1000000000000 and 0 <= clen <= 67108864`
- Returns `len(result) >= 0`

| ro | text_vaddr | clen | line_off | returns |
| --- | --- | --- | --- | --- |
| "" | 4194424 | 64 | -1 | "" |
| b"TRNLINE1\x01\x00\x00\x00\x05\x00\x00\x00\x00\x00\x00\x00\x07\x00\x00\x00a.trn" | 4194424 | 32 | 0 | b"6\x00\x00\x00\x04\x00\x1d\x00\x00\x00\x01\x01\x01\xfb\x0e\x0d\x00\x01\x01\x01\x01\x00\x00\x00\x01\x00\x00\x01\x00a.trn\x00\x00\x00\x00\x00\x00\x09\x02x\x00@\x00\x00\x00\x00\x00\x03\x06\x01\x02 \x00\x01\x01" |
