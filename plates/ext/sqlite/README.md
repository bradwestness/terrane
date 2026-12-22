# `ext/sqlite` — Embedded SQLite 3 for Terrane & Pave

First-party Terrane extension plate providing embedded, file-backed and in-memory **SQLite 3.55.0**
via Terrane's compile-time `## Wasm` streaming AOT compiler.

- **Single-file native deployment:** SQLite (`wasm/sqlite3.wasm`, 709 KB, public domain) is lifted
  and compiled ahead-of-time into native x86-64 / ARM64 machine code directly inside your
  executable — zero `libsqlite3.so` / `sqlite3.dll` runtime dependencies, zero interpreter overhead.
- **Capability-sandboxed persistence:** File-backed databases (`open_file(dir, "app.db")`) run over
  a minimal custom WASI Preview 1 VFS pinned strictly to preopen directory `dir` (with `open_file_readonly`
  enforcing `fs_ro = true`).
- **SQL-injection-safe by default:** Parameterized statements (`prepare`, `bind_int`, `bind_text`,
  `bind_null`, `step`, `col_int`, `col_text`, `query_json`), closure-driven transactions (`with_tx`),
  plus ergonomic one-liners (`exec`, `exec_one_text`, `exec_one_int`, `exec_two_text`,
  `query_scalar_int`, `query_all_json`).
- **Production migrations & single-writer/read-pool (`ext/sqlite/{migrate,pool}`):** WAL +
  `synchronous=NORMAL` + `foreign_keys=ON` + `busy_timeout` presets (`configure_production`),
  transactional SHA-256 checksum-verified schema migrations (`apply_migration`,
  `apply_migrations_pack`), and a single-writer + bounded read-only reader pool (`SqlitePool` with
  `pool_with_write` and round-robin `pool_with_read`).

## Usage

```lisp
(use ext/sqlite/db as sq)

(let db (call sq::open_file "./data" "notes.db"))
(let _s (call sq::exec db "CREATE TABLE IF NOT EXISTS notes(id INTEGER PRIMARY KEY, title TEXT, body TEXT);"))
(let _i (call sq::exec_two_text db "INSERT INTO notes(title, body) VALUES(?1, ?2)" "Hello" "Stored in SQLite!"))
(let json (call sq::query_all_json db "SELECT id, title, body FROM notes ORDER BY id DESC"))
(let _c (call sq::close db))
```

## Reproducing `wasm/sqlite3.wasm`

`wasm/sqlite3.wasm` is compiled from the public-domain SQLite `3.55.0` amalgamation (`sqlite-amalgamation-3550000.zip`)
plus a minimal WASI Preview 1 VFS (`-DSQLITE_OS_OTHER=1`) and `sq_*` export shim using `clang --target=wasm32-wasip1`
against `wasi-sysroot-35.0+m` (`-Os -fno-exceptions -mno-multivalue -mno-reference-types -mno-simd128
-ffunction-sections -fdata-sections -DSQLITE_THREADSAFE=0 -DSQLITE_TEMP_STORE=3 -DSQLITE_OMIT_WAL=1
-DSQLITE_OMIT_LOAD_EXTENSION=1 -DSQLITE_OMIT_DEPRECATED=1 -DSQLITE_OMIT_UTF16=1 -DSQLITE_DQS=0`),
linked with `lld -flavor wasm --no-entry --gc-sections --strip-all -lc` and pinned by BLAKE3-256 in `_plate.trn.v.md`.
