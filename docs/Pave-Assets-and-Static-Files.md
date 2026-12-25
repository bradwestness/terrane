# Pave: Static Assets, Compression & Media Streaming

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

Pave gives you three declarative asset modes in `_plate.trn.v.md`, zero-copy kernel `sendfile` streaming for large media, and transparent `.br` / `.gz` content negotiation—all without external bundlers or CDN build steps.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. Declarative `## Assets` Modes

Declare mounts in your Plate manifest `_plate.trn.v.md`:

```markdown
## Assets
- `/static/` <- `assets/` (embed)
- `/media/` <- `public/media/` (disk)
- `/cdn/` <- `https://cdn.example.com/v1/` (external)
```

At compile time, Terrane synthesizes `<plate>/assets` with verified lookup and serving functions:

### Mode A: `(embed)` — Default for CSS, Icons, Fonts & Small Wasm
- Every file under `assets/` is hashed with **BLAKE3** at compile time and embedded directly into the native executable (zero runtime disk I/O).
- Use `@asset('app.css')` in views or `assets::url("app.css")` in `.trn` to get immutable fingerprinted URLs like `/static/app.8f3a1c2e.css`.
- Serve in one line with automatic `ETag`, `304 Not Modified`, `Content-Type`, and `Cache-Control: public, max-age=31536000, immutable`:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use my_app/assets as assets)

(if (call app::req_method_is req "GET")
  (then
    (let path (call app::req_path_bytes req))
    (let inm  (call app::req_header_bytes req "if-none-match"))
    (let env  (call assets::serve path inm))
    (if (gt (len env) 0)
      (then (do (call app::res_send_envelope res env)) (ret unit)))))
```

</details>

Additional helpers synthesized on `<plate>/assets`:
- `assets::url(rel_path) -> bytes` — Fingerprinted URL (or `""` if unknown)
- `assets::etag(rel_path) -> bytes` — Quoted BLAKE3 ETag
- `assets::mime(rel_path) -> bytes` — MIME content type
- `assets::inline(rel_path) -> bytes` — Raw embedded bytes (e.g. for inline CSS or SVG)

### Mode B: `(disk)` — Large or Mutable Media
- Keeps large files (images, video, podcasts, user uploads) **out of the compiled binary** while validating at compile time that the relative directory exists.
- Look up the configured root via `assets::mount_root("/media/")` and stream directly from disk with `ext/pave/static` or `ext/http/app::res_static_file`.

### Mode C: `(external)` — CDN Prefix
- Validates `https://` or `http://` at compile time and resolves `assets::url("/cdn/hero.webp")` straight to `"https://cdn.example.com/v1/hero.webp"` without touching local disk.

---

## 2. Runtime Disk Streaming (`ext/pave/static`)

For `(disk)` directories, user uploads, or seekable `<video>` / `<audio>` files, use **`ext/pave/static`** (`Only: alloc, fs, net`):

- **Z3-proved path confinement (`static_resolve_safe_path`):** Rejects NUL bytes, backslashes, leading/double slashes, dotfiles (`.` / `..` / `.env`), and percent-encoded traversal (`%2e`, `%2f`, `%5c`, `%00`).
- **O(1) BLAKE3 ETag (`static_file_etag` + `static_etag_matches`):** Computes a deterministic 16-hex ETag from relative path, exact file size (`O(log N)` `pread` probes up to 16 GiB), and leading bytes—never hashes multi-gigabyte files into RAM.
- **RFC 9110 Byte Ranges (`static_parse_range`):** Z3 statically proves `0 <= start <= end < total_len` for `start-end`, `start-`, and `-suffix` ranges, serving `206 Partial Content` (or `416 Range Not Satisfiable`) via kernel **`fs.sendfile`** (with automatic 64 KB `pread` fallback on Windows).

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/pave/static as pstatic)
(use my_app/assets as assets)

; Inside a raw socket handler (or after checking path prefix):
(let root (call assets::mount_root "/media/"))
(let code (call pstatic::static_serve_file
            cfd root "/media/" target req_headers "public, max-age=3600" keep_alive))
; Returns 0 if outside /media/, or HTTP status served: 200, 206, 304, 403, 404, 416
```

</details>

---

## 3. Zero-Copy `ext/http/app::res_static_file` with `.br` / `.gz` Negotiation

Inside an `ext/http/app` handler, `app::res_static_file` serves files from a directory with traversal checks, zero-copy kernel `fs.sendfile` (coalescing small `<= 16 KiB` files directly into `tx_buf`), and automatic pre-compressed sidecar negotiation (`.br` > `.gz` > raw file based on `Accept-Encoding`):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(if (call app::req_path_starts_with req "/public/")
  (then
    (let rel (call app::req_path_suffix req "/public/"))
    (do (call app::res_static_file res req "./public" rel))
    (ret unit)))
```

</details>

---

## 4. Dynamic Response Compression (Gzip & Opt-In Brotli)

For dynamic JSON/HTML payloads in `ext/http/app`:
- **Built-in zero-alloc Gzip (`ext/http/app`):** Reuses each worker's `DeflateScratch` with zero per-request allocations:
  <details>
  <summary>Under the hood: agent-synthesized <code>.trn</code></summary>

  ```lisp
  (let j (call app::res_jb res))
  ; ... populate JsonBuilder ...
  (do (call app::res_send_jb_auto_gzip res req 200 j))
  ```

  </details>
- **Strictly opt-in Brotli (`ext/http/brotli`):** Negotiates `br > gzip > identity` using a reusable per-worker `BrotliScratch` (`brotli_scratch_new`), adding zero Brotli dictionary weight to apps that do not import it:
  <details>
  <summary>Under the hood: agent-synthesized <code>.trn</code></summary>

  ```lisp
  (use ext/http/brotli as hbr)

  ; Allocate `br_scratch` once per worker:
  (let br_scratch (call hbr::brotli_scratch_new))
  ; Inside handler:
  (do (call hbr::res_send_jb_auto_compress res req 200 j br_scratch))
  ```

  </details>
- **Envelope middleware (`ext/http/middleware`):** For `std/http/server` envelopes, `apply_server_middleware` supports negotiated `zstd > gzip > deflate` plus security headers and CORS in a single batched allocation.

---

**Previous:** [[Views, Layouts & Templates|Pave-Views-and-Templates]] · **Next:** [[HATEOAS & Browser Wasm|Pave-HATEOAS-and-Browser-Wasm]]
