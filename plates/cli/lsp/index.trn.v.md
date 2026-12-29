# cli/lsp/index

Pure-alloc document indexer for `terrane lsp`: line/cursor token extraction, `(use ... as ...)`
alias resolution, `.trn` definition lookup, VerifiedMark `.trn.v.md` contract hover extraction,
Pave `views/*` `@asset`/`@svg`/`{{ param }}` resolution, and LSP `DocumentSymbol[]` generation.

## Permissions
- Only: `alloc`

## Dependencies
- `std` (allow: `alloc`)

## Limits
- Overflow: checked

## Behavior

### `lsp_line_slice(text: bytes, line0: int) -> bytes`

Returns the 0-based line `line0` from `text` (without trailing `\r`/`\n`), or empty bytes if out of range.

| text | line0 | returns |
| --- | --- | --- |
| "a\nb\nc" | 1 | "b" |
| "a\r\nb\r\n" | 0 | "a" |
| "a" | 5 | "" |

### `lsp_word_at(text: bytes, line0: int, col0: int) -> bytes`

Extracts the identifier or qualified symbol (`a::b`, `std/math/float::exp`, `foo_bar`) under `(line0, col0)`.

| text | line0 | col0 | returns |
| --- | --- | --- | --- |
| "  (call flt::exp x)" | 0 | 14 | "flt::exp" |
| "### `dec_add(a: Decimal)`" | 0 | 7 | "dec_add" |

### `lsp_resolve_use_alias(trn_src: bytes, alias: bytes) -> bytes`

Resolves `(use <module_path> as <alias>)` inside `trn_src`, returning `<module_path>` or empty bytes if not declared.

| trn_src | alias | returns |
| --- | --- | --- |
| "(module demo\n  (use std/math/float as flt)\n)" | "flt" | "std/math/float" |
| "(module demo)" | "flt" | "" |

### `lsp_find_def_line(trn_src: bytes, sym: bytes) -> int`

Finds the 0-based line number of `(fn sym`, `(const sym`, `(struct sym`, or `(enum sym` in `trn_src`, or `-1` if absent.

| trn_src | sym | returns |
| --- | --- | --- |
| "(module m\n  (fn add_one\n    (params)\n  )\n)" | "add_one" | 1 |
| "(module m\n  (const MAX i64 9)\n)" | "MAX" | 1 |
| "(module m)" | "missing" | -1 |

### `lsp_find_spec_sym_line(spec_src: bytes, sym: bytes) -> int`

Finds the 0-based line number of a `### \`sym(...)\`` export heading or `` - `sym` `` entry in a `.trn.v.md` file, or `-1` if absent.

| spec_src | sym | returns |
| --- | --- | --- |
| "# demo\n\n## Behavior\n\n### `add_one(x: int) -> int`\n" | "add_one" | 4 |

### `lsp_extract_spec_hover(spec_src: bytes, sym: bytes) -> bytes`

Extracts a VerifiedMark Markdown hover card for `sym` from `spec_src` (signature heading, docstring, `Given`/`When`/`Returns` contracts, plus plate `Permissions` & `Limits`). Returns empty bytes if `sym` is not documented in `spec_src`.

### `lsp_view_ref_at(text: bytes, line0: int, col0: int) -> bytes`

Inspects a Tarmac view template at `(line0, col0)` and returns `"asset:<path>"` for `@asset('...')`,
`"svg:<path>"` for `@svg('...')`, `"wasm:<name>"` for `@wasm('...')`, `"view:<path>"` for
`@extends('...')` / `@include('...')`, `"param:<name>"` for `{{ name }}` / `@raw(name)`, or empty bytes.

| text | line0 | col0 | returns |
| --- | --- | --- | --- |
| "<link href=\"@asset('app.css')\">" | 0 | 22 | "asset:app.css" |
| "<span>@svg('icons/ok.svg')</span>" | 0 | 15 | "svg:icons/ok.svg" |
| "@wasm('app')" | 0 | 8 | "wasm:app" |
| "@extends('layouts/base.tmc.html')" | 0 | 14 | "view:layouts/base.tmc.html" |
| "@include('partials/nav.tmc.html')" | 0 | 14 | "view:partials/nav.tmc.html" |
| "<h1>{{ title }}</h1>" | 0 | 9 | "param:title" |
| "@raw(body_html)" | 0 | 7 | "param:body_html" |

### `lsp_view_param_type(view_src: bytes, name: bytes) -> bytes`

Looks up `name: <type>` inside the `@params` header of `view_src`, returning `<type>` or empty bytes.

| view_src | name | returns |
| --- | --- | --- |
| "<!-- @params title: bytes, count: int -->\n<h1>{{ title }}</h1>" | "count" | "int" |
| "<!-- @params title: bytes -->\n" | "missing" | "" |

### `lsp_document_symbols_json(text: bytes, kind: int) -> bytes`

Builds an LSP `DocumentSymbol[]` JSON array for `.trn.v.md` (`kind == 1`), `.trn` (`kind == 2`), or
Tarmac view templates (`kind == 3`, indexing `@extends`, `@slot`, `@yield`, and `@include`).

### `lsp_extract_line_from_err(msg: bytes) -> int`

Extracts a 0-based line index from `"line N"` inside an error message (defaulting to `0`).

| msg | returns |
| --- | --- |
| "E0104 (undefined function) [code=14, line=12]" | 11 |
| "view error at line 5: unclosed tag" | 4 |
| "plain error" | 0 |
