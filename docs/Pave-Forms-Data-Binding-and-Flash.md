# Pave: Forms, Data Binding, Validation, Uploads & Flash

*Part of the [[Pave Web Framework|Pave-Web-Framework]] documentation.*

Pave provides zero-boilerplate data binding (URL-encoded forms, query strings, JSON, `terrane gen` codecs, and streaming `multipart/form-data` uploads), structured `FormErrors` validation (`ext/pave/forms`), and one-shot AEAD-encrypted flash cookies (`ext/pave/flash`).

> **Spec-first note:** Declare capabilities and `## Dependencies` in `_plate.trn.v.md`; your AI agent reads module signatures and `## Guidance` steering directly via `terrane mcp` (`terrane_std_catalog`) and synthesizes `.trn/`. Expand any **Under the hood** block to inspect the `.trn`.

---

## 1. Data Binding Patterns

### URL-Encoded Forms & Query Strings
For standard HTML `<form method="post">` and `pave-post` submissions:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/http/app as app)
(use ext/pave/app as papp)

; URL-decoded form fields with safe fallbacks
(let title (call papp::req_form_or req "title" ""))
(let email (call papp::req_form_or req "email" ""))
(let age_s (call papp::req_form_or req "age" ""))

; Query parameters (zero-alloc integer or URL-decoded string)
(let page  (call app::req_query_i64 req "page" 1))
(let query (call papp::req_query_decoded req "q" ""))
```

</details>

### JSON Data Binding (Zero-Copy `std/json/parser` & `terrane gen`)
For JSON APIs (`Content-Type: application/json`), decode directly from `req`'s body slice with zero intermediate copies:

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use std/json/parser as jp)
(use std/json/builder as jb)

; Option A: Direct zero-copy field extraction from Request body slice
(let raw  (get req raw))
(let boff (call app::req_body_off req))
(let blen (call app::req_body_len req))
(let name (call jp::get_string_at raw boff blen "name"))
(let qty  (call jp::get_i64_at    raw boff blen "qty" 0))
(let flag (call jp::get_bool_at   raw boff blen "active" false))

; Option B: Schema-generated typed records via `terrane gen` (OpenAPI / SQL / Protobuf / GraphQL)
; Generated codecs emit slice-native zero-copy decoders and reusable-JsonBuilder encoders:
(let item (call gen_item::decode_Item_json_slice raw boff (add boff blen)))
(let j (call app::res_jb res))
(do (call gen_item::encode_Item_json_into item j))
(do (call app::res_send_jb res 200 j))
```

</details>

---

## 2. Structured Validation (`ext/pave/forms`)

`ext/pave/forms` (`Only: alloc`) collects field-keyed validation errors into a `FormErrors` struct and renders them as either **XSS-escaped HTML** (`errors_render_html`) or **RFC 9457 `422` JSON** (`errors_render_problem_json`).

### Built-In Validators

| Function | Rule |
| :--- | :--- |
| `validate_required(e, field, val, msg)` | At least one non-ASCII-whitespace byte |
| `validate_len(e, field, val, min, max, msg)` | `min <= len(val) <= max` (Z3-proved exact) |
| `validate_email(e, field, val, msg)` | Valid `local@domain.tld`, no whitespace/controls, `<= 254` bytes |
| `validate_int_range(e, field, raw, lo, hi, msg)` | Strict base-10 signed integer within `[lo, hi]` |
| `errors_add(e, field, msg)` | Append custom domain/business-rule validation error |

### End-to-End `422` Validation Example (HTML + JSON Dual-Mode)

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/pave/app as papp)
(use ext/pave/forms as forms)

(let title (call papp::req_form_or req "title" ""))
(let email (call papp::req_form_or req "email" ""))
(let age   (call papp::req_form_or req "age" ""))

(let e (call forms::errors_new))
(let _1 (call forms::validate_required e "title" title "Title is required."))
(let _2 (call forms::validate_len e "title" title 3 80 "Title must be 3 to 80 characters."))
(let _3 (call forms::validate_email e "email" email "Enter a valid email address."))
(let _4 (call forms::validate_int_range e "age" age 13 120 "Age must be between 13 and 120."))

(if (call forms::errors_has_any e)
  (then
    (if (call papp::req_accepts_json req)
      (then
        (let pjson (call forms::errors_render_problem_json e "Validation Failed"))
        (do (call app::res_bytes_slice res 422 "application/problem+json; charset=utf-8"
                  pjson 0 (len pjson)))
        (ret unit)))
    ; Pave HATEOAS inline 422 swap: injects `<ul class="pave-errors" role="alert">...</ul>`
    ; into `#form-errors` without resetting the user's form inputs!
    (do (call papp::res_pave_headers res 422 (call forms::errors_render_html e)
              "#form-errors" "innerHTML" "formInvalid" ""))
    (ret unit)))
```

</details>

Corresponding HTML template:
```html
<div id="form-errors"></div>
<form pave-post="/signup" pave-target="#main" pave-disabled-elt="this" pave-reset="true">
  <input name="title" required>
  <input name="email" type="email" required>
  <input name="age" type="number">
  <button type="submit">Create</button>
</form>
```

---

## 3. Streaming `multipart/form-data` File Uploads

Enable `pave-encoding="multipart/form-data"` on your `<form>` (so `ext/pave/client` sends native browser `FormData` with `<input type="file">`), then parse parts with **zero payload copying** via `ext/pave/forms`:

```html
<form pave-post="/upload" pave-encoding="multipart/form-data" pave-target="#gallery"
      pave-indicator="#upload-spin" pave-disabled-elt="this">
  <input name="album" type="text">
  <input name="photo" type="file" accept="image/*">
  <button type="submit">Upload</button>
</form>
```

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use ext/pave/forms as forms)

(let ct  (call app::req_header_bytes req "content-type"))
(let bnd (call forms::form_multipart_boundary ct))
(if (eq (len bnd) 0)
  (then (do (call papp::res_problem res 400 "Bad Request" "Expected multipart/form-data")) (ret unit)))

(let body  (call app::req_body_decoded req))
(let album (call forms::multipart_field body bnd "album"))
(let file  (call forms::multipart_file body bnd "photo"))

(if (not (get file ok))
  (then (do (call papp::res_problem res 400 "Bad Request" "Missing photo part")) (ret unit)))

; Zero-copy subslice of uploaded file bytes + parsed metadata:
(let fname (get file filename))
(let ftype (get file content_type))
(let bytes (call forms::multipart_part_bytes body file))
```

</details>

For multi-file uploads, iterate every part sequentially with `multipart_next(body, bnd, cursor)` using a 1-element `buf` cursor (`cursor[0] = 0`). Note that `ext/http/app` automatically switches to its lazy `4 MiB` large-request buffer when uploads exceed the standard request buffer.

---

## 4. One-Shot AEAD Flash Messages (`ext/pave/flash`)

Display a confirmation banner ("Note saved!") across a `303 See Other` or `Pave-Redirect` without needing server-side session storage. `ext/pave/flash` (`Only: alloc, rng`) seals `(level, message)` into an authenticated-encrypted `__pave_flash` cookie (HKDF-SHA256 + ChaCha20-Poly1305 AEAD via `ext/auth/session`, 5-minute TTL, `HttpOnly; SameSite=Lax`):

<details>
<summary>Under the hood: agent-synthesized <code>.trn</code></summary>

```lisp
(use std/time/clock as clk)
(use ext/http/app as app)
(use ext/pave/app as papp)
(use ext/pave/flash as flash)

; 1. On POST /notes — queue sealed flash cookie + smart redirect (zero body copy):
(let now (call clk::now_sec))
(do (call app::res_set_cookie res (call flash::flash_set_cookie secret "success" "Note created!" now is_https)))
(do (call papp::res_redirect res req "/notes"))

; 2. On GET /notes — read directly from raw Cookie header, render XSS-safe banner, and expire cookie:
(let fmsg (call flash::flash_read_cookie secret (call app::req_header_bytes req "cookie") now))
(let banner_html (call flash::flash_render_html fmsg)) ; <div class="pave-flash pave-flash-success" role="status">...</div>
(if (get fmsg ok)
  (then (do (call app::res_set_cookie res (call flash::flash_clear_cookie is_https)))))
(do (call app::res_html res 200 page_html))
```

</details>

Allowed flash levels (`info`, `success`, `warning`, `error`) are normalized automatically so attacker-controlled CSS classes cannot be injected, and messages are capped at 2048 bytes and HTML-escaped.

---

**Previous:** [[HATEOAS & Browser Wasm|Pave-HATEOAS-and-Browser-Wasm]] · **Next:** [[Auth, Sessions, CSRF & Policies|Pave-Auth-Security-and-Policies]]
