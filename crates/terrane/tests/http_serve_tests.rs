//! Live TCP & virtual HTTP/1.1 integration tests for Terrane HTTP API Plates (`## Routes`,
//! `std/http/server`, and `HttpPlateServer` / `terrane serve`).

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use terrane::spec::{HttpPlateServer, ServePlateConfig, parse_spec, validate_routes};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn send_http(addr: SocketAddr, method: &str, path: &str, body: &str) -> (u16, String, String) {
    let mut stream = TcpStream::connect(addr).expect("connect TCP");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).expect("write request");
    stream.flush().expect("flush");

    let mut raw = String::new();
    stream.read_to_string(&mut raw).expect("read response");
    let (hdrs, resp_body) = raw.split_once("\r\n\r\n").expect("HTTP header/body split");
    let status = hdrs
        .lines()
        .next()
        .expect("status line")
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse::<u16>()
        .expect("u16 status");
    (status, hdrs.to_owned(), resp_body.to_owned())
}

#[test]
fn http_plate_server_serves_orders_api_over_live_tcp_with_persistent_db() {
    let cfg = ServePlateConfig {
        host: "127.0.0.1".to_owned(),
        port: 0,
        plates_root: repo_root().join("plates"),
        verify_before_serve: true,
        ..ServePlateConfig::default()
    };
    let server = Arc::new(
        HttpPlateServer::bind(Some(Path::new("orders_api")), &cfg).expect("bind orders_api server"),
    );
    let addr = server.local_addr().expect("local addr");
    assert_eq!(server.routes().len(), 5);

    // Serve 10 sequential requests on a background thread using `serve_one` (zero sleep/polling).
    let srv_bg = Arc::clone(&server);
    let handle = thread::spawn(move || {
        for _ in 0..10 {
            srv_bg.serve_one().expect("serve one HTTP request");
        }
    });

    // 1. GET /health -> 200 OK with X-Terrane-Fuel header
    let (s1, h1, b1) = send_http(addr, "GET", "/health", "");
    assert_eq!(s1, 200);
    assert!(h1.contains("X-Terrane-Fuel:"), "missing fuel header: {h1}");
    assert_eq!(b1, r#"{"service":"orders_api","status":"ok"}"#);

    // 2. POST /orders -> 201 Created
    let (s2, _, b2) = send_http(addr, "POST", "/orders", r#"{"id":"ord-42","cents":1999}"#);
    assert_eq!(s2, 201);
    assert_eq!(b2, r#"{"id":"ord-42","cents":1999,"paid":false}"#);

    // 3. Duplicate POST /orders -> 409 Conflict
    let (s3, _, _) = send_http(addr, "POST", "/orders", r#"{"id":"ord-42","cents":1999}"#);
    assert_eq!(s3, 409);

    // 4. GET /orders/ord-42 -> 200 OK (persisted across TCP requests!)
    let (s4, _, b4) = send_http(addr, "GET", "/orders/ord-42", "");
    assert_eq!(s4, 200);
    assert_eq!(b4, r#"{"id":"ord-42","cents":1999,"paid":false}"#);

    // 5. POST /orders/ord-42/pay -> 200 OK (paid=true)
    let (s5, _, b5) = send_http(addr, "POST", "/orders/ord-42/pay", "");
    assert_eq!(s5, 200);
    assert_eq!(b5, r#"{"id":"ord-42","cents":1999,"paid":true}"#);

    // 6. Second pay -> 409 Conflict
    let (s6, _, _) = send_http(addr, "POST", "/orders/ord-42/pay", "");
    assert_eq!(s6, 409);

    // 7. PUT /orders/ord-42 -> 405 Method Not Allowed with Allow header
    let (s7, h7, _) = send_http(addr, "PUT", "/orders/ord-42", "{}");
    assert_eq!(s7, 405);
    assert!(
        h7.contains("Allow: GET, DELETE"),
        "expected Allow header, got:\n{h7}"
    );

    // 8. GET /missing -> 404 Not Found
    let (s8, _, _) = send_http(addr, "GET", "/missing", "");
    assert_eq!(s8, 404);

    // 9. DELETE /orders/ord-42 -> 204 No Content
    let (s9, _, b9) = send_http(addr, "DELETE", "/orders/ord-42", "");
    assert_eq!(s9, 204);
    assert_eq!(b9, "");

    // 10. GET /orders/ord-42 after delete -> 404 Not Found
    let (s10, _, _) = send_http(addr, "GET", "/orders/ord-42", "");
    assert_eq!(s10, 404);

    handle.join().expect("server thread finished cleanly");
}

#[test]
fn validate_routes_rejects_duplicates_bad_params_and_non_bytes_return() {
    let spec = parse_spec(
        "# bad/api\n\
         ## Routes\n\
         - `GET /items/:id` -> `get_one`\n\
         - `GET /items/:other` -> `get_two`\n\
         - `POST /items` -> `bad_ret`\n\
         ## Behavior\n\
         ### `get_one(id: bytes) -> bytes`\n\
         ### `get_two(unknown: bytes) -> bytes`\n\
         ### `bad_ret() -> int`\n",
    )
    .expect("parse spec");

    let mut failures = Vec::new();
    validate_routes(&spec, &mut failures);
    assert!(
        failures
            .iter()
            .any(|f| f.stage == "routes" && f.message.contains("duplicate HTTP route")),
        "expected duplicate route error, got: {failures:#?}"
    );
    assert!(
        failures
            .iter()
            .any(|f| f.stage == "routes" && f.message.contains("parameter 'unknown'")),
        "expected unknown parameter error, got: {failures:#?}"
    );
    assert!(
        failures
            .iter()
            .any(|f| f.stage == "routes" && f.message.contains("must return 'bytes'")),
        "expected non-bytes return error, got: {failures:#?}"
    );
}

fn write_temp_htmx_demo_plate() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "terrane-htmx-serve-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let trn_dir = dir.join(".trn");
    std::fs::create_dir_all(&trn_dir).expect("mkdir temp plate");

    std::fs::write(
        dir.join("_plate.trn.v.md"),
        "# htmx_demo\n\n## Permissions\n- Only: `alloc`\n\n## Limits\n- Wasm size: <= 32 KB\n- Fuel: <= 500,000\n",
    )
    .expect("write _plate.trn.v.md");

    std::fs::write(
        dir.join("app.trn.v.md"),
        r"# htmx_demo/app

## Permissions
- Only: `alloc`

## Dependencies
- `std/html` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `htmx` (allow: `alloc`)

## Limits
- Overflow: checked

## Routes
- `POST /todos` -> `add_todo`

## Behavior

### `add_todo(headers: bytes, body: bytes) -> bytes`

Decodes `title` from an HTML form submission, renders an HTMX partial when `HX-Request: true` (or a wrapped `<main>` fragment otherwise), and attaches `HX-Trigger` and `Cache-Control` response headers.

- Returns `len(result) >= 32`
",
    )
    .expect("write app.trn.v.md");

    std::fs::write(
        trn_dir.join("app.trn"),
        r#"(module htmx_demo/app
  (fn add_todo
    (params (ref headers bytes) (ref body bytes))
    (eff alloc)
    (ret bytes)
    (body
      (let title (call std/http/server::form_param body "title"))
      (let h (call std/html/builder::html_new 128))
      (if (call htmx/http::is_hx_request headers)
        (then
          (do (call std/html/builder::html_open h "li"))
          (do (call htmx/attrs::hx_swap_oob h "true"))
          (do (call std/html/builder::html_text h title))
          (do (call std/html/builder::html_close h "li")))
        (else
          (do (call std/html/builder::html_open h "main"))
          (do (call std/html/builder::html_text h title))
          (do (call std/html/builder::html_close h "main"))))
      (let html (call std/html/builder::html_finish h))
      (let r0 (call std/http/server::ok_html html))
      (let r1 (call htmx/http::hx_with_trigger r0 "todoAdded"))
      (ret (call std/http/server::with_header r1 "Cache-Control" "no-store"))))
)
"#,
    )
    .expect("write app.trn");
    dir
}

#[test]
fn http_plate_server_serves_htmx_html_and_custom_headers_over_live_tcp() {
    let dir = write_temp_htmx_demo_plate();

    let cfg = ServePlateConfig {
        host: "127.0.0.1".to_owned(),
        port: 0,
        plates_root: repo_root().join("plates"),
        verify_before_serve: true,
        ..ServePlateConfig::default()
    };
    let server =
        Arc::new(HttpPlateServer::bind(Some(dir.as_path()), &cfg).expect("bind htmx_demo server"));
    let addr = server.local_addr().expect("local addr");

    let srv_bg = Arc::clone(&server);
    let handle = thread::spawn(move || {
        for _ in 0..2 {
            srv_bg.serve_one().expect("serve one request");
        }
    });

    // 1. HTMX request with `HX-Request: true` and URL-encoded XSS payload
    let form = "title=Buy+%3Cmilk%3E";
    let mut stream1 = TcpStream::connect(addr).expect("connect TCP 1");
    let req1 = format!(
        "POST /todos HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/x-www-form-urlencoded\r\nHX-Request: true\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{form}",
        form.len()
    );
    stream1.write_all(req1.as_bytes()).expect("write req 1");
    stream1.flush().expect("flush 1");
    let mut raw1 = String::new();
    stream1.read_to_string(&mut raw1).expect("read resp 1");
    let (hdrs1, body1) = raw1.split_once("\r\n\r\n").expect("split 1");
    assert!(hdrs1.starts_with("HTTP/1.1 200 OK"), "bad status: {hdrs1}");
    assert!(hdrs1.contains("Content-Type: text/html; charset=utf-8"));
    assert!(hdrs1.contains("HX-Trigger: todoAdded"));
    assert!(hdrs1.contains("Cache-Control: no-store"));
    assert_eq!(body1, r#"<li hx-swap-oob="true">Buy &lt;milk&gt;</li>"#);

    // 2. Non-HTMX request (no `HX-Request` header) renders `<main>` wrapper
    let (s2, hdrs2, body2) = send_http(addr, "POST", "/todos", form);
    assert_eq!(s2, 200);
    assert!(hdrs2.contains("Content-Type: text/html; charset=utf-8"));
    assert_eq!(body2, "<main>Buy &lt;milk&gt;</main>");

    handle.join().expect("server thread finished");
    let _ = std::fs::remove_dir_all(&dir);
}
