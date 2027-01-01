# ext/slipform/blog

Pure, Z3-verified blog-generation helpers for Slipform static sites (`Only: alloc`): TOML
frontmatter string-array parsing, reading-time calculation, UTF-8 safe excerpt truncation,
ISO-8601 date formatting and future-date filtering, shortcode/component attribute parsing,
XML/JSON string escaping, and Schema.org `BlogPosting` / `WebSite` JSON-LD builders.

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

### `toml_array_values(md: bytes, key: bytes) -> bytes`

Extracts quoted string items from a TOML frontmatter array assignment `key = ["A", "B"]` inside a
leading `+++` frontmatter block (including under `[taxonomies]` tables), returning them as
newline-delimited lines (`"A\nB\n"`), or `""` if absent.

- Returns `len(result) >= 0`

| md | key | returns |
| --- | --- | --- |
| "+++\ntitle = \"Post\"\n[taxonomies]\ncategories = [\"DotNet\", \"Web\"]\n+++\nBody" | "categories" | "DotNet\nWeb\n" |
| "+++\ntitle = \"Post\"\n+++\nBody" | "categories" | "" |

### `blog_reading_time(plain: bytes, wpm: int) -> int`

Counts whitespace-delimited words in `plain` and returns rounded-up reading time in minutes
(minimum `1`), clamping `wpm` to `[50, 1000]`.

- Returns `result >= 1`

| plain | wpm | returns |
| --- | --- | --- |
| "" | 200 | 1 |
| "one two three four five" | 200 | 1 |

### `blog_truncate_excerpt(plain: bytes, max_bytes: int) -> bytes`

Truncates `plain` to at most `max_bytes` bytes (clamped to `[16, 4096]`) at a UTF-8 character and
word boundary, appending `"…"` when truncation occurs.

- Returns `len(result) >= 0`

| plain | max_bytes | returns |
| --- | --- | --- |
| "Short summary" | 160 | "Short summary" |
| "Alpha beta gamma delta epsilon" | 20 | "Alpha beta gamma…" |

### `blog_format_date(iso_date: bytes, style: int) -> bytes`

Formats a `YYYY-MM-DD` ISO date string according to `style`: `0` = full month (`"January 15, 2025"`),
`1` = short month (`"Jan 15, 2025"`), `2` = RFC 3339 UTC timestamp (`"2025-01-15T00:00:00Z"`),
`3` = year only (`"2025"`), `4` = short month + day (`"Jan 15"`). Returns `iso_date` unchanged
when malformed.

- Returns `len(result) >= 0`

| iso_date | style | returns |
| --- | --- | --- |
| "2025-01-05" | 0 | "January 5, 2025" |
| "2025-01-05" | 1 | "Jan 5, 2025" |
| "2025-01-05" | 2 | "2025-01-05T00:00:00Z" |
| "2025-01-05" | 3 | "2025" |
| "2025-01-05" | 4 | "Jan 5" |

### `blog_date_is_after(date_a: bytes, date_b: bytes) -> bool`

Returns `true` when ISO-8601 `YYYY-MM-DD` date `date_a` is strictly later than `date_b`
(both at least 10 bytes); returns `false` if either date is shorter than 10 bytes or `date_a <= date_b`.

| date_a | date_b | returns |
| --- | --- | --- |
| "2026-06-01" | "2026-04-17" | true |
| "2026-04-17" | "2026-04-17" | false |
| "2025-12-31" | "2026-01-01" | false |

### `blog_component_attr(tag: bytes, name: bytes) -> bytes`

Extracts the unquoted value of `name="..."` or `name='...'` from a Tarmac-style Slipform Markdown
directive (e.g., `@figure(filename="a.png", alt="Demo")`) or tag, or `""` if absent.

- Returns `len(result) >= 0`

| tag | name | returns |
| --- | --- | --- |
| "@figure(filename=\"a.png\", alt=\"Demo\")" | "filename" | "a.png" |
| "@figure(filename=\"a.png\", alt=\"Demo\")" | "alt" | "Demo" |
| "@figure(filename=\"a.png\")" | "caption" | "" |

### `blog_xml_escape(s: bytes) -> bytes`

Escapes `&`, `<`, `>`, `"`, and `'` for XML / Atom / RSS documents and strips illegal XML 1.0
control bytes (`< 0x20` except tab, LF, CR).

- Returns `len(result) >= 0`

| s | returns |
| --- | --- |
| "A & <B>" | "A &amp; &lt;B&gt;" |

### `blog_json_escape(s: bytes) -> bytes`

Escapes `"`, `\`, HTML-breaking `<`, `>`, `&`, `'`, and control characters (`\n`, `\r`, `\t`,
`< 0x20`) for script-safe RFC 8259 JSON string literals.

- Returns `len(result) >= 0`

| s | returns |
| --- | --- |
| "hi \"world\"\n" | "hi \\\"world\\\"\\n" |

### `blog_json_ld_post(title: bytes, desc: bytes, url: bytes, date_iso: bytes, author: bytes, site_url: bytes, image_url: bytes) -> bytes`

Builds a valid Schema.org `BlogPosting` JSON-LD document (omitting `"image"` when `image_url` is empty).

- Returns `len(result) >= 32`

### `blog_json_ld_site(name: bytes, desc: bytes, url: bytes, author: bytes) -> bytes`

Builds a valid Schema.org `WebSite` JSON-LD document.

- Returns `len(result) >= 32`
