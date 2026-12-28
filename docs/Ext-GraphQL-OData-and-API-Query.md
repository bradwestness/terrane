# GraphQL, OData v4 & Unified Query Pushdown (`ext/query`, `ext/graphql`, `ext/odata`)

Terrane provides first-class, **100% pure-allocation (`Only: alloc`), Z3-verified** Plates for
building public **GraphQL**, **OData v4**, and **REST** APIs without over-fetching, SQL injection,
or hidden contracts buried inside `.trn/` files.

---

## 1. Architecture: Top-Level Contracts + Unified `QueryPlan + CEL1` Pushdown

Every API protocol in Terrane shares two core principles:

1. **Public API contracts stay human-auditable at the top level:**
   - **GraphQL:** Keep your schema in a top-level `schema.graphql` SDL file, validate it at startup
     with `ext/graphql/sdl::sdl_validate`, serve it verbatim at `GET /graphql/sdl`, and gate live
     `__schema` introspection (`allow_introspection = false` in production).
   - **OData v4:** Emit or serve a typed OData v4 CSDL XML contract (`<edmx:Edmx Version="4.0">`)
     at `GET /odata/$metadata` (`ext/odata/metadata::odata_csdl_metadata_xml`) alongside the JSON
     Service Document at `GET /odata`.
   - **REST:** Generate OpenAPI 3.1 (`terrane openapi <plate>`) and runnable `.http` companion
     files (`ext/query/rest_docs::format_http_requests_file`) compatible with VS Code REST Client,
     JetBrains HTTP Client, and `hurl`.
2. **Zero over-fetching via `ext/query/plan::QueryPlan` + `CEL1`:**
   - GraphQL selection sets + `where:` (`ext/graphql/core::gql_to_query_plan`), OData v4 system
     query options (`$select`, `$filter`, `$orderby`, `$top`, `$skip`, `$count`, `$expand` via
     `ext/odata/core::parse_odata_query`), and REST query strings (`ext/query/plan::parse_rest_query`)
     all lower into the **same** Z3-verified `QueryPlan` struct whose filter predicate is a
     canonical **`CEL1`** expression (`std/cel/ast`).
   - `ext/query/plan::plan_to_sql` compiles the plan against an explicit `"col:type\n..."` column
     allowlist via `ext/cel/sql` + `ext/sql/driver`:
     - **Never emits `SELECT *`:** Only the exact requested columns are projected (`SELECT "id", "customer" FROM ...`), and undeclared/internal columns (such as `password_hash` or `secret_note`) fail closed.
     - **Dialect-safe parameterized SQL:** Produces `?1` (SQLite), `$1` (PostgreSQL), `?` (MySQL/Cassandra), `@p1` + `OFFSET ... ROWS FETCH NEXT ... ROWS ONLY` (MSSQL), and `{p1:Type}` (ClickHouse) with typed TLV parameter lists directly executable by `ext/sqlite/db::query_json_tlv` and `ext/postgres`/`ext/mysql`/`ext/mssql`.
     - **N+1-free relation loading:** `plan_to_batch_in_sql` compiles batched DataLoader `WHERE <fk_col> IN (...)` queries with typed parameters (capped at `MAX_BATCH_IDS = 500`).
     - **In-memory test parity:** `plan_eval_json_array` executes the exact same `QueryPlan` over JSON arrays via `ext/cel/eval` with strict column projection and pagination — zero database required for unit tests.

```text
  GraphQL POST /graphql       OData v4 GET /odata/Orders?$...      REST GET /api/orders?fields=...
  (SDL + depth/node caps)     ($filter -> CEL1 + CSDL $metadata)   (OpenAPI 3.1 + .http companions)
             │                              │                                    │
             └──────────────────────────────┼────────────────────────────────────┘
                                            ▼
                        ext/query/plan::QueryPlan (Only: alloc, Z3-clamped)
                        select_csv  |  filter_cel (CEL1)  |  order_by  |  limit/offset
                                            │
                   ┌────────────────────────┴────────────────────────┐
                   ▼                                                 ▼
     plan_to_sql / plan_to_count_sql /                  plan_eval_json_array
     plan_to_batch_in_sql (ext/cel/sql)                 (ext/cel/eval in-memory)
     -> SQLite, Postgres, MySQL, MSSQL,                 -> Zero-DB unit tests &
        ClickHouse, Cassandra (zero SELECT *)              in-memory collections
```

---

## 2. Fail-Closed Production Playgrounds & Security Ceilings

All interactive developer UIs are **zero-CDN** (self-contained HTML + inline Lucide SVG icons) and
**disabled fail-closed by default** (`playground_enabled: bool`):

| Protocol | Playground Helper | Default Production Behavior (`false`) |
| :--- | :--- | :--- |
| **GraphQL** | `ext/graphql/playground::render_graphql_playground` + `ext/graphql/http::gql_handle_meta_route` | `GET /graphql` returns `404` JSON error; `POST /graphql` `__schema` introspection returns `403` when `allow_introspection = false`. |
| **OData v4** | `ext/odata/playground::render_odata_playground` + `ext/odata/http::odata_handle_meta_route` | `GET /odata/playground` returns `404` OData JSON error while `GET /odata` and `GET /odata/$metadata` remain available. |
| **REST OpenAPI** | `ext/query/rest_docs::render_openapi_explorer` | Returns `""` so your route handler returns `404` unless `API_PLAYGROUND=1` is set in dev/staging via `ext/config`. |

### Z3-Verified DoS & Injection Guards

- **GraphQL depth & complexity caps:** `parse_graphql_query` enforces hard selection depth
  (`<= min(max_depth, 16)`) and total selection-node count (`<= min(max_nodes, 256)`) with
  Z3-proved recursive termination (`decreases`).
- **OData `$filter` -> `CEL1` validation:** `odata_filter_to_cel` translates OData v4 operators
  (`eq`, `ne`, `gt`, `ge`, `lt`, `le`, `and`, `or`, `not`, `contains`, `startswith`, `endswith`,
  and `''` quote escaping) and verifies the output with `std/cel/ast::cel_is_valid_expr`. Malformed
  filters fail closed before touching SQL.
- **Clamped pagination:** `plan_clamp` mechanically proves `1 <= limit <= 1000` and `offset >= 0`.
- **Zero ambient authority:** All three Plates (`ext/query`, `ext/graphql`, `ext/odata`) require
  **`Only: alloc`**, bridging cleanly into `ext/http/app` via `res_send_envelope(res, env)`.

---

## 3. Capabilities & Dependencies

Add only the sub-plates your service needs in `_plate.trn.v.md`:

```markdown
## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/http` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/query` (allow: `alloc`)
- `ext/graphql` (allow: `alloc`)
- `ext/odata` (allow: `alloc`)
- `ext/http` (allow: `alloc, async, clock, fs, io, net, rng`)
- `ext/sqlite` (allow: `alloc, io, fs`)
```

---

## 4. Authorization, Row-Level Security (RLS) & Mutations (`ext/query/{auth,mutate}`)

Every protocol shares the same pure `Only: alloc` CEL authorization and parameterized write compiler:

- **Operation & Field-Level CEL Auth (`ext/query/auth`):**
  - `api_check_op_policy(policy_cel, sub, role, tenant, op, resource)` gates `query` vs. `mutation` (GraphQL) or `read`/`create`/`update`/`delete` (OData/REST) fail-closed via `ext/cel/eval`.
  - `api_check_fields_policy(fields_csv, field_policies, ...)` blocks restricted fields (e.g., `margin_cents:auth.role == 'admin'`) before SQL compilation.
- **Row-Level Security (RLS) Pushdown (`plan_with_rls_filter`, `rls_combine_cel`):**
  - Wraps trusted tenant/owner predicates as `"(<rls_cel>) && (<user_filter>)"` so user-supplied GraphQL `where:`, OData `$filter`, or REST `?filter=` expressions can never escape tenant isolation.
- **Unified SQL Mutations (`ext/query/mutate`):**
  - `plan_to_insert_sql`, `plan_to_update_sql`, and `plan_to_delete_sql` validate JSON payloads against an explicit `writable_schema` allowlist (rejecting immutable columns like `id`/`owner_id`), require a non-empty `WHERE` CEL predicate on `UPDATE`/`DELETE` (preventing full-table writes), renumber shifted `WHERE` placeholders automatically, and support column-projected `RETURNING <cols>` (never `RETURNING *`).
  - GraphQL `mutation { createNote(input: { ... }) { id title } }` and `$input` variables populate `ParsedGqlQuery.args_json`; OData v4 entity-key paths (`/odata/Orders('PO-1001')`, `/odata/Notes(42)`) parse via `odata_parse_entity_path` + `odata_key_filter_cel`.
- **Playground Auth Headers:** All three zero-CDN Playgrounds (`ext/graphql/playground`, `ext/odata/playground`, `ext/query/rest_docs`) include an optional `Authorization` header input for testing authenticated operations in dev/staging.

---

## 5. Declarative `## GraphQL` & `## OData` Spec-Section Codegen (`terrane gen`)

Rather than manually synchronizing your top-level `schema.graphql` or `metadata.csdl.xml` with
schema allowlist strings, declare `## GraphQL` or `## OData` right in `_plate.trn.v.md` (validated
natively by `terrane lint` / `terrane verify`):

```markdown
## GraphQL
- Schema: `schema.graphql`
- Endpoint: `/graphql`
- Table: `notes`
- Dialect: `sqlite`
- Auth: `op == 'query' || auth.role == 'editor' || auth.role == 'admin'`
```

```markdown
## OData
- Metadata: `metadata.csdl.xml`
- Endpoint: `/odata`
- Namespace: `Northstar`
- EntitySet: `Orders`
- Table: `orderhub_orders`
- Dialect: `postgres`
- Key: `order_id`
```

Then run `terrane gen` to emit Z3-verified, BLAKE3 drift-locked contract modules (`graphql_contract.trn.v.md` / `odata_contract.trn.v.md`), runnable `.http` companions, and `gen.graphql.lock` / `gen.odata.lock`:

```bash
# Generate + verify zero drift in CI
terrane gen graphql examples/notes
terrane gen graphql examples/notes --check

terrane gen odata examples/orderhub
terrane gen odata examples/orderhub --check

# Export OpenAPI 3.1 AND a runnable .http companion in one command
terrane openapi examples/notes -o notes-openapi.json --http notes-rest.http

# `terrane init my_api --api` also scaffolds a runnable `requests.http` companion automatically
terrane init my_api --api
```

---

## 6. Module Reference

| Plate | Module | Key Exports |
| :--- | :--- | :--- |
| `ext/query` | `plan` | `QueryPlan`, `plan_new`, `plan_clamp`, `parse_rest_query`, `plan_to_sql`, `plan_to_count_sql`, `plan_to_batch_in_sql`, `plan_sql_is_ok`, `plan_sql_text`, `plan_sql_params`, `plan_sql_error`, `plan_eval_json_array` |
| `ext/query` | `auth` | `api_auth_context_json`, `api_check_op_policy`, `api_check_fields_policy`, `rls_combine_cel`, `plan_with_rls_filter` |
| `ext/query` | `mutate` | `plan_to_insert_sql`, `plan_to_update_sql`, `plan_to_delete_sql` |
| `ext/query` | `rest_docs` | `render_openapi_explorer`, `format_http_requests_file` |
| `ext/graphql` | `sdl` | `sdl_validate`, `sdl_to_introspection_json` |
| `ext/graphql` | `core` | `ParsedGqlQuery`, `parse_graphql_query`, `gql_is_mutation`, `gql_to_query_plan`, `gql_ok_json`, `gql_error_json` |
| `ext/graphql` | `playground` | `render_graphql_playground` |
| `ext/graphql` | `http` | `gql_extract_request_query`, `gql_extract_request_variables`, `gql_handle_meta_route`, `gql_introspection_response` |
| `ext/odata` | `core` | `ODataEntityPath`, `odata_filter_to_cel`, `odata_filter_is_ok`, `odata_filter_cel`, `odata_filter_error`, `parse_odata_query`, `odata_parse_entity_path`, `odata_key_filter_cel`, `odata_collection_json`, `odata_error_json` |
| `ext/odata` | `metadata` | `odata_service_doc_json`, `odata_csdl_metadata_xml`, `odata_csdl_validate` |
| `ext/odata` | `playground` | `render_odata_playground` |
| `ext/odata` | `http` | `odata_handle_meta_route` |

<details>
<summary>Under the hood: wiring GraphQL + OData v4 over SQLite in <code>ext/http/app</code></summary>

```lisp
; 1. GraphQL meta routes (GET /graphql/sdl + env-gated GET /graphql Playground)
(let g_meta (call gh::gql_handle_meta_route method path "/graphql" "Orders API" sdl sample_q pg_on))
(if (gt (len g_meta) 0) (then (do (call app::res_send_envelope res g_meta)) (ret unit)))

; 2. GraphQL POST /graphql -> QueryPlan -> parameterized column-projected SQLite query
(let pq (call gc::parse_graphql_query qstr vars 6 64))
(if (get pq is_introspection)
  (then (do (call app::res_send_envelope res (call gh::gql_introspection_response sdl allow_intro))) (ret unit)))
(let plan (call gc::gql_to_query_plan pq 20 100))
(let compiled (call qp::plan_to_sql plan "orders" schema sq::DIALECT_SQLITE))
(let rows (call sdb::query_json_tlv db (call qp::plan_sql_text compiled) (call qp::plan_sql_params compiled)))
(do (call app::res_json res 200 (call gc::gql_ok_json (get pq root_field) rows)))

; 3. OData v4 meta routes (GET /odata, GET /odata/$metadata, env-gated GET /odata/playground)
(let o_meta (call oh::odata_handle_meta_route method path "/odata" svc_root "Orders API" "Orders" "Orders" "id,customer" csdl pg_on))
(if (gt (len o_meta) 0) (then (do (call app::res_send_envelope res o_meta)) (ret unit)))

; 4. OData v4 GET /odata/Orders?$select=id,customer&$filter=total_cents ge 500&$count=true
(let oplan (call oc::parse_odata_query "Orders" raw_query "id,customer" 20 100))
(let ocomp (call qp::plan_to_sql oplan "orders" schema sq::DIALECT_SQLITE))
(let orows (call sdb::query_json_tlv db (call qp::plan_sql_text ocomp) (call qp::plan_sql_params ocomp)))
(do (call app::res_json res 200 (call oc::odata_collection_json svc_root "Orders" (get oplan select_csv) orows false 0)))
```

</details>
