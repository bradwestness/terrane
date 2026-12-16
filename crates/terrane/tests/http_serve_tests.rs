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
