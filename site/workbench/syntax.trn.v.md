# site_workbench/syntax

Pure-Terrane live syntax highlighters (`highlight_trn_lines`, `highlight_spec_lines`,
`highlight_smt2`, `highlight_wit`) and VerifiedMark boundary diagnostic line locator
(`find_spec_boundary_line`) for the Interactive Workbench, backed by `ext/slipform/highlight`.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/slipform` (allow: `alloc`)

## Limits
- Wasm size: <= 48 KB
- Memory: <= 2 MB
- Fuel: <= 2,000,000
- Overflow: checked

## Behavior

### `highlight_trn_lines(source: bytes, err_lines_csv: bytes) -> bytes`

Highlights Terrane `.trn` S-expression source via `ext/slipform/highlight` and wraps each line in
`<span class="pg-code-line[ is-error]">...</span>` preserving 1:1 line fidelity with the editor
overlay. `err_lines_csv` is a comma-separated list of 1-based error line numbers (e.g. `"4,9"`).

- Returns `len(result) >= 0`

| source | err_lines_csv | returns |
| --- | --- | --- |
| "(ret 1)" | "" | "<span class=\"pg-code-line\"><span class=\"tok-pun\">(</span><span class=\"tok-kw\">ret</span> <span class=\"tok-num\">1</span><span class=\"tok-pun\">)</span></span>" |

### `highlight_spec_lines(source: bytes, err_lines_csv: bytes) -> bytes`

Highlights VerifiedMark `.trn.v.md` specification source via `ext/slipform/highlight` and wraps
each line in `<span class="pg-code-line[ is-error]">...</span>`.

- Returns `len(result) >= 0`

| source | err_lines_csv | returns |
| --- | --- | --- |
| "# demo" | "" | "<span class=\"pg-code-line\"><span class=\"tok-kw\"># </span><span class=\"tok-ty\">demo</span></span>" |

### `highlight_smt2(source: bytes) -> bytes`

Highlights SMT-LIB2 verification condition bundles via `ext/slipform/highlight`.

- Returns `len(result) >= 0`

| source | returns |
| --- | --- |
| "(check-sat)" | "<span class=\"tok-pun\">(</span><span class=\"tok-kw\">check-sat</span><span class=\"tok-pun\">)</span>" |

### `highlight_wit(source: bytes) -> bytes`

Highlights generated Component Model `.wit` interfaces (`//` comments, WIT keywords, primitive
types, punctuation, and numeric literals) with HTML escaping.

- Returns `len(result) >= 0`

| source | returns |
| --- | --- |
| "package a:b;" | "<span class=\"tok-kw\">package</span> a<span class=\"tok-pun\">:</span>b<span class=\"tok-pun\">;</span>" |

### `find_spec_boundary_line(spec_text: bytes, message: bytes) -> int`

Locates the 1-based line number in `spec_text` corresponding to a boundary verification failure
message (`capability` -> `- Only:/Allow:/Deny:`, `wasm`/`limit`/`ceiling` -> `- Wasm size:/Memory:/Fuel:`,
`export` -> ``### `...``), defaulting to `1`.

- Returns `result >= 1`

| spec_text | message | returns |
| --- | --- | --- |
| "# demo\n\n## Permissions\n- Only: `pure`\n" | "module uses disallowed capability [fs]" | 4 |
| "# demo\n\n## Limits\n- Wasm size: <= 4 KB\n" | "wasm size limit exceeded" | 4 |
| "# demo\n\n### `foo() -> int`\n" | "missing export foo" | 3 |
| "" | "anything" | 1 |
