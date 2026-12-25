# Pave: Routing, Controllers & Content Negotiation

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

Pave applications run directly on **`ext/http/app`**—Terrane's zero-allocation, multi-core HTTP/1.1 runtime (`SO_REUSEPORT` + `epoll`/`kqueue`/`io_uring` + automatic per-request `arena_scope` reclamation)—bridged by **`ext/pave/router`** and **`ext/pave/app`**.

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. Booting a Pave Server

Use `ext/http/app::serve_app` for fixed ports, or `ext/http/server::bind_reuseport` + `ext/http/app::serve_app_listener` when you want ephemeral `--port 0` discovery and clean startup logging:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(module my_app/main
  (use std/alloc/str_buf as sb)
  (use std/io/console as con)
  (use ext/http/server as hsrv)
  (use ext/http/app as app)
  (use ext/pave/app as papp)
  (use ext/pave/router as router)

  (fn handle_http
    (params (ref req app::Request) (mut res app::Response))
    (eff alloc clock fs io net rng)
    (ret unit)
    (body
      (if (call papp::handle_dev_and_favicon res req "") (then (ret unit)))
      (if (call app::req_is req "GET" "/")
        (then (do (call app::res_html res 200 "<h1>Hello from Pave</h1>")) (ret unit)))
      (do (call papp::res_negotiate_error res req 404 "Not Found" "Route not found."))
      (ret unit)))

  (fn main
    (params)
    (eff alloc async clock fs io net rng)
    (ret i64)
    (body
      (let lis (call hsrv::bind_reuseport "127.0.0.1" 8080))
      (if (not (get lis ok)) (then (ret 1)))
      (do (call con::println "Listening on http://127.0.0.1:8080"))
      ; workers = 0 auto-detects CPU cores; pass 1 for single-worker in-process state
      (let rc (call app::serve_app_listener "127.0.0.1" (get lis fd) (get lis port) 0 false
                    (fn_ref app::AppHandler handle_http)))
      (do (call hsrv::close_server lis))
      (ret rc)))
)
```

</details>

### Why `ext/http/app` Is the Pit of Success
- **Automatic per-request `arena_scope`:** Every request's temporary slices, parsed form values, and HTML buffers are reclaimed in O(1) as soon as `handle_http` returns—no GC pauses and zero RSS growth under load.
- **Reusable per-worker buffers:** Grab `app::res_sb(res)` (`StrBuf`) or `app::res_jb(res)` (`JsonBuilder`) to write templates or JSON directly into pre-allocated worker scratch memory with zero intermediate copies.
- **Per-worker state (`app_worker_run`):** Need a per-thread SQLite handle or PostgreSQL connection? Use `app::app_worker_run` to initialize the connection once per worker thread before entering the event loop.

---

## 2. Typed Multi-Parameter Routing

`ext/pave/router` (and its `ext/pave/app` shorthands) supports literal segments, string parameters (`:name`), strict signed 64-bit integer parameters (`:name:int`), and trailing wildcards (`*path`) with zero heap allocation:

| Pattern | Matches | Rejects |
| :--- | :--- | :--- |
| `"/notes"` | `"/notes"`, `"/notes?q=a"` | `"/notes/1"` |
| `"/orgs/:org/notes/:id:int"` | `"/orgs/acme/notes/42"` | `"/orgs/acme/notes/abc"`, `"/orgs//notes/42"` |
| `"/files/*path"` | `"/files/css/app.css"` | `"/files/"` |

### Extracting Parameters Directly from `app::Request`

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
; 1. Single integer parameter (zero allocation; returns fallback -1 on mismatch or non-int)
(let note_id (call papp::req_param_i64 req "/notes/:id:int/pin" "id" -1))
(if (ge note_id 0)
  (then
    (if (call app::req_method_is req "POST")
      (then ... (ret unit)))
    (do (call papp::res_method_not_allowed res req "POST"))
    (ret unit)))

; 2. Multiple parameters using a stack-reusable 16-slot span buffer
(let spans (alloc 16))
(if (call papp::req_route_match req "/orgs/:org/notes/:id:int" spans)
  (then
    (let org (call papp::req_param_str req "/orgs/:org/notes/:id:int" "org"))
    (let id  (call papp::req_param_i64 req "/orgs/:org/notes/:id:int" "id" -1))
    ...))

; 3. Trailing wildcard capture
(let rel (call papp::req_param_str req "/files/*path" "path"))
```

</details>

### Route Groups & Reverse URL Generation

Avoid hardcoding duplicated prefixes or string-concatenating URLs by sharing pattern constants and formatting URLs via `url_for_*` (which automatically RFC 3986 percent-encodes `:param` segments):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(const ROUTE_NOTE_PIN bytes "/notes/:id:int/pin")
(const ROUTE_ORG_NOTE bytes "/orgs/:org/notes/:id:int")

; Group joining (normalizes leading/trailing slashes)
(let api_note (call router::route_group_path "/api/v1/" "/notes/:id:int"))
; => "/api/v1/notes/:id:int"

; Reverse URL formatting
(let pin_url  (call router::url_for_1_i64 ROUTE_NOTE_PIN 42))
; => "/notes/42/pin"

(let org_url  (call router::url_for_2 ROUTE_ORG_NOTE "acme corp" "42"))
; => "/orgs/acme%20corp/notes/42"
```

</details>

---

## 3. Query Parameters & Headers

| Helper | Behavior |
| :--- | :--- |
| `app::req_is(req, "GET", "/items")` | Zero-alloc exact method + path check |
| `app::req_path_starts_with(req, "/api/")` | Zero-alloc path prefix check |
| `app::req_path_bytes(req)` | Zero-copy `bytes` subslice of path (no `?query`) |
| `app::req_target_bytes(req)` | Zero-copy `bytes` subslice of full `path[?query]` target |
| `app::req_query_i64(req, "page", 1)` | Zero-alloc integer query parameter with fallback |
| `papp::req_query_decoded(req, "q", "")` | URL-decoded query parameter with fallback |
| `app::req_header_bytes(req, "user-agent")` | Case-insensitive zero-copy header value |
| `app::req_accepts_encoding(req, "gzip")` | Case-insensitive `Accept-Encoding` check |

### Zero-Alloc Custom Response Headers & Cookies

Queue any number of custom headers or `Set-Cookie` values directly into `res`'s reusable per-worker buffer (`app::res_header`, `app::res_set_cookie`, `app::res_redirect_status`) before calling `res_html`, `res_json`, `res_send_sb`, `res_send_jb`, `res_empty`, or any `ext/pave/app::res_*` helper—emitting everything in one pass with **zero body copies** and CRLF injection protection:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(do (call app::res_header res "Content-Security-Policy" csp))
(do (call app::res_set_cookie res sid_cookie))
(do (call app::res_set_cookie res flash_cookie))
(do (call app::res_html res 200 html))
```

</details>

---

## 4. Content Negotiation, `405 Allow` & RFC 9457 `problem+json`

Dual-mode Pave apps (serving both HTML browsers and JSON API clients on the same binary, like `examples/notes`) use `Accept` negotiation so API callers automatically receive RFC 9457 `application/problem+json` while browsers receive clean XSS-escaped HTML error pages:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
; Check client preference (FMT_JSON = 2, FMT_HTML = 1)
(if (call papp::req_accepts_json req)
  (then
    (let j (call app::res_jb res))
    (do (call jb::json_begin_object j))
    (do (call jb::json_field_i64 j "id" note_id))
    (do (call jb::json_end_object j))
    (do (call app::res_send_jb res 200 j))
    (ret unit)))

; Negotiated errors (RFC 9457 JSON when Accept prefers JSON; HTML otherwise)
(do (call papp::res_negotiate_error res req 404 "Not Found" "Note does not exist."))

; Always emit RFC 9457 application/problem+json (for /api/* routes)
(do (call papp::res_problem res 400 "Bad Request" "Invalid note payload."))

; 405 Method Not Allowed with mandatory Allow header (JSON or HTML per Accept)
(do (call papp::res_method_not_allowed res req "GET, POST"))
```

</details>

RFC 9457 JSON output format:
```json
{"type":"about:blank","title":"Not Found","status":404,"detail":"Note does not exist."}
```

---

## 5. Full-Page vs Partial SSR & Smart Redirects

When a route serves both direct browser navigation (`GET /notes?q=rust`) and Pave HATEOAS partial updates (`Pave-Request: true` without `Pave-Boosted: true`):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
; Automatically returns partial_html for Pave partial requests, or full_html for
; full-page / boosted navigations, always attaching `Vary: Pave-Request`.
(do (call papp::res_page_or_partial res req full_html partial_html))

; Zero-copy SSR directly from app::res_sb(res):
(let b (call app::res_sb res))
(do (call v_index::render_into (get b data) ...)) ; or str_buf_push_bytes
(do (call papp::res_html_sb res b))               ; 200 text/html
(do (call papp::res_partial_sb res b))            ; 200 text/html + Vary: Pave-Request
```

</details>

For redirects after mutations (POST-Redirect-GET):
<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
; Sends `200 OK` + `Pave-Redirect: /notes` for Pave requests,
; or `303 See Other` + `Location: /notes` for regular browser form posts.
; Automatically neutralizes unsafe schemes (e.g. `javascript:`) to `/`.
(do (call papp::res_redirect res req "/notes"))
```

</details>

---

**Previous:** [[Pave Web Framework|Pave-Web-Framework]] · **Next:** [[Views, Layouts & Templates|Pave-Views-and-Templates]]
