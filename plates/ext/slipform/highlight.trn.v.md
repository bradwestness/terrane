# ext/slipform/highlight

Pure, Z3-verified build-time syntax highlighter matching
`editors/tree-sitter-terrane/queries/highlights.scm` and
`editors/tree-sitter-tarmac/queries/highlights.scm` (`tok-kw`, `tok-ct`, `tok-ty`, `tok-fn`,
`tok-str`, `tok-num`, `tok-op`, `tok-cm`, `tok-err`, `tok-pun`) for `.trn`, `.trn.v.md`,
Tarmac/HTML (`.trn.html`, `tarmac`, `html`, `xml`, `svg`), SMT-LIB2, shell/PowerShell, JSON,
SQL, GraphQL, HTTP, TOML/YAML/INI, C#, JavaScript/TypeScript, Rust, and CEL code blocks, plus
in-place HTML `<pre class="... language-*"><code>` highlighting.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/text` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 1,200
- Overflow: checked

## Behavior

### `highlight_code(code: bytes, lang: bytes) -> bytes`

Returns HTML-escaped, syntax-highlighted markup using semantic `<span class="tok-*">` spans for
`code` under language identifier `lang` (case-insensitive: `trn`/`terrane`/`lisp`, `smt2`/`smt`,
`markdown`/`md`/`verifiedmark`, `tarmac`/`html`/`xml`/`svg`, `bash`/`sh`/`shell`/`powershell`,
`json`, `sql`, `graphql`/`gql`, `http`, `toml`/`yaml`/`ini`/`cfg`, `csharp`/`cs`/`c#`,
`javascript`/`js`/`typescript`/`ts`, `rust`/`rs`, `cel`, falling back to plain HTML escaping for
unknown languages).

- Returns `len(result) >= 0`

| code | lang | returns |
| --- | --- | --- |
| "" | "trn" | "" |
| "(ret 1)" | "trn" | "<span class=\"tok-pun\">(</span><span class=\"tok-kw\">ret</span> <span class=\"tok-num\">1</span><span class=\"tok-pun\">)</span>" |
| "<script>" | "txt" | "&lt;script&gt;" |

### `highlight_html_blocks(html: bytes) -> bytes`

Scans static HTML for `<pre class="... language-<lang>"><code>...</code></pre>` blocks, unescapes
their inner HTML entities, applies `highlight_code`, and returns the updated HTML document.

- Returns `len(result) >= 0`

| html | returns |
| --- | --- |
| "<p>ok</p>" | "<p>ok</p>" |
| "<pre class=\"code-plate language-trn\"><code>(ret 1)</code></pre>" | "<pre class=\"code-plate language-trn\"><code><span class=\"tok-pun\">(</span><span class=\"tok-kw\">ret</span> <span class=\"tok-num\">1</span><span class=\"tok-pun\">)</span></code></pre>" |
