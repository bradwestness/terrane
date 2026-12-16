//! End-to-end tests for self-hosted `OpenAPI` 3.1.0 + JSON Schema 2020-12 export
//! (`compiler/doc_emit.wasm::emit_openapi_json` and `terrane openapi [target] [-o <path>]`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use terrane::wasm::export_openapi_self_hosted;

fn terrane_bin() -> &'static str {
    env!("CARGO_BIN_EXE_terrane")
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

#[test]
fn terrane_openapi_exports_valid_openapi_3_1_for_orders_api_plate() {
    let root = repo_root();
    let out = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["openapi", "orders_api"])
        .output()
        .expect("run terrane openapi orders_api");
    assert!(
        out.status.success(),
        "terrane openapi orders_api failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let doc: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("valid OpenAPI 3.1 JSON");
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(
        doc["jsonSchemaDialect"],
        "https://spec.openapis.org/oas/3.1/dialect/base"
    );
    assert_eq!(doc["info"]["title"], "orders_api/api");
    assert_eq!(
        doc["info"]["x-terrane-permissions"],
        serde_json::json!(["alloc", "db"])
    );
    assert_eq!(doc["info"]["x-terrane-limits"]["max_wasm_bytes"], 49_152);
    assert_eq!(doc["info"]["x-terrane-limits"]["max_arena_bytes"], 524_288);
    assert_eq!(doc["info"]["x-terrane-limits"]["max_fuel"], 500_000);

    // Paths grouped properly with `{id}` templates (GET + DELETE share `/orders/{id}`).
    let paths = doc["paths"].as_object().expect("paths object");
    assert_eq!(paths.len(), 4);
    assert!(paths["/health"]["get"].is_object());
    assert!(paths["/orders"]["post"].is_object());
    assert!(paths["/orders/{id}"]["get"].is_object());
    assert!(paths["/orders/{id}"]["delete"].is_object());
    assert!(paths["/orders/{id}/pay"]["post"].is_object());

    assert_orders_api_schemas_and_responses(&doc);
}

fn assert_orders_api_schemas_and_responses(doc: &serde_json::Value) {
    let paths = doc["paths"].as_object().expect("paths object");

    // Path param `id` inherits `maxLength: 64` from `Given len(id) <= 64`.
    let get_params = paths["/orders/{id}"]["get"]["parameters"]
        .as_array()
        .expect("parameters");
    assert_eq!(get_params.len(), 1);
    assert_eq!(get_params[0]["name"], "id");
    assert_eq!(get_params[0]["in"], "path");
    assert_eq!(get_params[0]["required"], true);
    assert_eq!(get_params[0]["schema"]["type"], "string");
    assert_eq!(get_params[0]["schema"]["maxLength"], 64);

    // `create_order` requestBody references inferred JSON Schema in `components.schemas`.
    assert_eq!(
        paths["/orders"]["post"]["requestBody"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/create_order_request"
    );
    let create_schema = &doc["components"]["schemas"]["create_order_request"];
    assert_eq!(create_schema["type"], "object");
    assert_eq!(create_schema["properties"]["id"]["type"], "string");
    assert_eq!(create_schema["properties"]["cents"]["type"], "integer");
    assert_eq!(
        create_schema["required"],
        serde_json::json!(["id", "cents"])
    );

    // Multi-step scenario isolation: `pay_order` includes 200/402/409, NOT 201 or 204 from sibling steps.
    let pay_resps = paths["/orders/{id}/pay"]["post"]["responses"]
        .as_object()
        .expect("pay responses");
    assert!(pay_resps.contains_key("200"));
    assert!(pay_resps.contains_key("402"));
    assert!(pay_resps.contains_key("409"));
    assert!(!pay_resps.contains_key("201"));
    assert!(!pay_resps.contains_key("204"));

    // 204 No Content omits `content`; 4xx references `ErrorResponse`.
    assert!(paths["/orders/{id}"]["delete"]["responses"]["204"]["content"].is_null());
    assert_eq!(
        paths["/orders"]["post"]["responses"]["400"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/ErrorResponse"
    );
}

#[test]
fn terrane_openapi_writes_pretty_json_with_out_flag() {
    let root = repo_root();
    let stdout_out = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["openapi", "orders_api"])
        .output()
        .expect("run terrane openapi");
    assert!(stdout_out.status.success());
    let expected: serde_json::Value =
        serde_json::from_slice(&stdout_out.stdout).expect("parse stdout");

    let tmp = std::env::temp_dir().join(format!(
        "terrane_openapi_test_{}_{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let out_file = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["openapi", "orders_api", "-o", tmp.to_str().expect("utf8")])
        .output()
        .expect("run terrane openapi -o");
    assert!(
        out_file.status.success(),
        "terrane openapi -o failed: {}",
        String::from_utf8_lossy(&out_file.stderr)
    );
    let written = fs::read_to_string(&tmp).expect("read written openapi.json");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&written).expect("parse written"),
        expected
    );
    let _ = fs::remove_file(&tmp);
}

#[test]
fn export_openapi_covers_all_json_schema_types_query_headers_and_escaping() {
    let spec = r#"# shop/catalog

Catalog API with "quoted" & escaped\path description.

## Permissions
- Only: `alloc, http`

## Routes
- `GET /items/:slug` -> `get_item`
- `PUT /items/:slug` -> `upsert_item`

## Behavior

### `get_item(slug: bytes, query: bytes, headers: bytes) -> bytes`

Fetches an item by "slug".

- Given `len(slug) <= 32`
- Returns `len(result) >= 8`

### `upsert_item(slug: bytes, body: bytes) -> bytes`

Creates or updates an item.

- Given `len(slug) <= 32`
- Returns `len(result) >= 8`

#### Scenario: upserts full typed json payload
- When `upsert_item('{"title":"Mug","qty":3,"price":12.50,"active":true,"note":null,"tags":["a"],"meta":{"v":1}}')`
- Then `status == 200`
"#;

    let raw = export_openapi_self_hosted(spec).expect("export openapi");
    let doc: serde_json::Value = serde_json::from_str(&raw).expect("valid JSON");
    assert_eq!(doc["openapi"], "3.1.0");
    assert_eq!(doc["info"]["title"], "shop/catalog");
    assert!(
        doc["info"]["description"]
            .as_str()
            .unwrap()
            .contains("\"quoted\" & escaped\\path")
    );

    let get_op = &doc["paths"]["/items/{slug}"]["get"];
    assert_eq!(get_op["x-terrane-reads-headers"], true);
    let params = get_op["parameters"].as_array().expect("params");
    assert_eq!(params.len(), 2);
    assert_eq!(params[0]["name"], "slug");
    assert_eq!(params[0]["in"], "path");
    assert_eq!(params[0]["schema"]["maxLength"], 32);
    assert_eq!(params[1]["name"], "query");
    assert_eq!(params[1]["in"], "query");

    let props = &doc["components"]["schemas"]["upsert_item_request"]["properties"];
    assert_eq!(props["title"]["type"], "string");
    assert_eq!(props["qty"]["type"], "integer");
    assert_eq!(props["price"]["type"], "number");
    assert_eq!(props["active"]["type"], "boolean");
    assert_eq!(props["note"]["type"], "null");
    assert_eq!(props["tags"]["type"], "array");
    assert_eq!(props["meta"]["type"], "object");
}

#[test]
fn terrane_openapi_rejects_plates_without_routes() {
    let root = repo_root();
    let empty = export_openapi_self_hosted("# pure/math\n## Permissions\n- Only: `pure`\n")
        .expect("export empty");
    assert_eq!(empty, "");

    let out = Command::new(terrane_bin())
        .current_dir(&root)
        .args(["openapi", "greeter"])
        .output()
        .expect("run terrane openapi greeter");
    assert!(
        !out.status.success(),
        "terrane openapi greeter must fail cleanly when no ## Routes exist"
    );
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("## Routes"),
        "expected helpful ## Routes error, got: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}
