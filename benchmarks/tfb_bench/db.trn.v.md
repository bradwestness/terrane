# tfb_bench/db

TFB-inspired embedded SQLite 3.55.0 database layer (`TfbDb`) backed by `ext/sqlite/db`: seeds the
10,000-row in-memory `World` table and 12-row `Fortune` table (including XSS & UTF-8 test rows),
prepares reusable statements per worker thread, and renders `/db`, `/queries`, `/fortunes` (via
Pave `views/fortunes.html` + `views/fortune_row.html`), and `/updates`.

## Permissions
- Only: `alloc, fs, io`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `ext/sqlite` (allow: `alloc, fs, io`)

## Limits
- Wasm size: <= 384 KB
- Memory: <= 8 MB
- Fuel: <= 50,000,000
- Overflow: checked

## Behavior

### `parse_queries_count(target: bytes) -> int`

Extracts the `queries` query parameter from `target` and clamps it per the TechEmpower spec:
missing, empty, non-numeric, or `< 1` returns `1`; values `> 500` return `500`.

- Returns `1 <= result <= 500`

| target | returns |
| --- | --- |
| "/queries" | 1 |
| "/queries?queries=0" | 1 |
| "/queries?queries=-5" | 1 |
| "/queries?queries=foo" | 1 |
| "/queries?queries=20" | 20 |
| "/queries?queries=999" | 500 |

### `open_and_seed(seed_state: int) -> TfbDb`

Opens a per-worker in-memory SQLite 3.55.0 database, seeds the 10,000-row `World` table and 12-row
`Fortune` table inside a single transaction, and compiles persistent prepared statements for
`/db`, `/queries`, `/fortunes`, and `/updates`.

- Unchecked: `example application I/O or stateful demo handler`

### `close_tfb_db(tdb: TfbDb) -> unit`

Finalizes prepared statements and closes the SQLite connection.

- Unchecked: `example application I/O or stateful demo handler`

### `handle_db(tdb: TfbDb, rng: buf) -> bytes`

Executes one parameterized `SELECT id, randomNumber FROM World WHERE id = ?1` for a random ID in
`1..=10000` and returns the JSON object `{"id":...,"randomNumber":...}`.

- Unchecked: `example application I/O or stateful demo handler`

### `handle_queries(tdb: TfbDb, rng: buf, count: int) -> bytes`

Executes `count` (`1..=500`) parameterized `SELECT` queries against `World` and returns the JSON
array `[{"id":...,"randomNumber":...}, ...]`.

- Unchecked: `example application I/O or stateful demo handler`

### `handle_fortunes(tdb: TfbDb) -> bytes`

Fetches all rows from `Fortune`, appends `{id: 0, message: "Additional fortune added at request time."}`,
sorts ascending by UTF-8 `message`, and renders HTML via Pave `views/fortune_row.html` +
`views/fortunes.html` with automatic XSS escaping.

- Unchecked: `example application I/O or stateful demo handler`

### `handle_updates(tdb: TfbDb, rng: buf, count: int) -> bytes`

Executes `count` (`1..=500`) `SELECT` + `UPDATE` pairs against `World` inside a SQLite transaction
and returns the updated JSON array.

- Unchecked: `example application I/O or stateful demo handler`

### `query_worlds_into(tdb: TfbDb, rng: buf, count: int, out_ids: buf, out_rns: buf) -> int`

Zero-allocation SQLite `SELECT` batch helper for `/db` and `/queries`: executes `count` (`1..=500`)
random `World` lookups and stores results directly into caller-owned `out_ids`/`out_rns`.

- Unchecked: `example application I/O or stateful demo handler`

### `update_worlds_into(tdb: TfbDb, rng: buf, count: int, out_ids: buf, out_rns: buf) -> int`

Zero-allocation SQLite `SELECT` + `UPDATE` transaction helper for `/updates`, storing updated rows
directly into caller-owned `out_ids`/`out_rns`.

- Unchecked: `example application I/O or stateful demo handler`

### `format_worlds_json(ids: buf, rns: buf, count: int, as_array: bool) -> bytes`

Pure/alloc JSON serializer formatting `ids[0..count)` / `rns[0..count)` as either a single object
(`as_array == false`) or JSON array (`as_array == true`), safe to run inside `(arena_scope ...)`.

- Unchecked: `example application I/O or stateful demo handler`

### `fetch_fortunes_into(tdb: TfbDb, out_ids: buf, out_offs: buf, out_lens: buf, out_slab: bytes) -> int`

Zero-allocation SQLite `SELECT id, message FROM Fortune` fetcher copying messages into caller-owned
`out_slab` and appending the required in-memory fortune (`id = 0`).

- Unchecked: `example application I/O or stateful demo handler`

### `render_fortunes_html(ids: buf, offs: buf, lens: buf, slab: bytes, cnt: int) -> bytes`

Sorts `cnt` fortunes ascending by UTF-8 message and renders them via Pave `views/fortune_row.html`
and `views/fortunes.html` with automatic XSS escaping, safe to run inside `(arena_scope ...)`.

- Unchecked: `example application I/O or stateful demo handler`

### `new_fortune_scratch() -> FortuneScratch`

Allocates reusable per-worker sort/render scratch buffers (`ord`, `row_d`, `row_c`, `page_d`,
`page_c`) for zero-allocation `/fortunes` rendering via `render_fortunes_html_into`.

- Unchecked: `example application I/O or stateful demo handler`

### `render_fortunes_html_into(ids: buf, offs: buf, lens: buf, slab: bytes, cnt: int, fs: FortuneScratch) -> int`

Sorts `cnt` fortunes ascending by UTF-8 message and renders them into caller-owned `fs.page_d` via
zero-copy Pave `slice` templates (`views/fortune_row.html` and `views/fortunes.html`), returning
the written HTML byte length (`0 <= result <= len(fs.page_d)`).

- Unchecked: `example application I/O or stateful demo handler`

### `parse_queries_slice(raw: bytes, q_off: int, q_len: int) -> int`

Zero-allocation parser extracting `queries=<n>` directly from the query-string slice
`raw[q_off..q_off + q_len)` and clamping to `1..=500` per the TechEmpower spec.

- Given `0 <= q_off and 0 <= q_len and q_off <= len(raw) and q_len <= len(raw) - q_off`
- Returns `1 <= result <= 500`

### `push_worlds_json(out: std/alloc/str_buf::StrBuf, ids: buf, rns: buf, count: int, as_array: bool) -> unit`

Appends the JSON encoding of `ids[0..count)` / `rns[0..count)` (object when `as_array == false`,
array when `as_array == true`) directly into caller-owned `out` without intermediate allocations.

- Unchecked: `example application I/O or stateful demo handler`
