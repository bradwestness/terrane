# cli/gen/api

Declarative `## GraphQL` and `## OData` spec-section codegen (`terrane gen graphql`,
`terrane gen odata`, `--check` BLAKE3 drift lock) plus OpenAPI 3.1 -> `.http` companion file
generator (`Only: alloc`). Reads top-level `## GraphQL` / `## OData` metadata from `_plate.trn.v.md`,
parses top-level `schema.graphql` SDL and `metadata.csdl.xml` OData v4 CSDL XML contracts, and
emits verified, drift-locked Terrane contract modules targeting `ext/query`, `ext/graphql`, and
`ext/odata` alongside runnable `.http` request collections.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Behavior

### `api_section_field(plate_md: bytes, section_name: bytes, key: bytes) -> bytes`
Extracts the trimmed value (stripping surrounding backticks) of bullet `- <key>: <value>` inside
`## <section_name>` of `plate_md`, or `""` if absent.

| plate_md | section_name | key | returns |
| --- | --- | --- | --- |
| "# notes\n\n## GraphQL\n- Schema: `schema.graphql`\n- Endpoint: `/graphql`\n" | "GraphQL" | "Schema" | "schema.graphql" |
| "# notes\n\n## OData\n- Metadata: `metadata.csdl.xml`\n" | "OData" | "Metadata" | "metadata.csdl.xml" |
| "# notes\n" | "GraphQL" | "Schema" | "" |

### `api_is_safe_rel_path(rel: bytes) -> bool`
Returns `true` iff `rel` is a non-empty relative path with no `..`, no leading `/`, and no `\`.

| rel | returns |
| --- | --- |
| "schema.graphql" | true |
| "api/schema.graphql" | true |
| "../secret.graphql" | false |
| "/etc/passwd" | false |
| "" | false |

### `gen_graphql_bundle(plate_md: bytes, sdl_src: bytes, plate_name: bytes) -> bytes`
Parses `## GraphQL` from `plate_md` and `sdl_src` (`schema.graphql`), validates the SDL and
extracts entity/input schemas, and returns a File Bundle TLV
(`[0x00][u32 count]([u32 plen][path][u32 blen][body])*`) containing `graphql_contract.trn.v.md`,
`.trn/graphql_contract.trn`, `graphql.http`, and BLAKE3 `gen.graphql.lock` — or `[0x01]<reason>`.
- Returns `len(result) >= 1`

| plate_md | sdl_src | plate_name | returns |
| --- | --- | --- | --- |
| "" | "" | "notes" | "\x01missing ## GraphQL section in _plate.trn.v.md" |

### `gen_odata_bundle(plate_md: bytes, csdl_src: bytes, plate_name: bytes) -> bytes`
Parses `## OData` from `plate_md` and `csdl_src` (`metadata.csdl.xml`), validates OData v4 CSDL XML
and extracts `<EntityType>` properties + `<Key>` + `<EntitySet>`, and returns a File Bundle TLV
containing `odata_contract.trn.v.md`, `.trn/odata_contract.trn`, `odata.http`, and BLAKE3
`gen.odata.lock` — or `[0x01]<reason>`.
- Returns `len(result) >= 1`

| plate_md | csdl_src | plate_name | returns |
| --- | --- | --- | --- |
| "" | "" | "orderhub" | "\x01missing ## OData section in _plate.trn.v.md" |

### `gen_check_api_lock(lock_txt: bytes, plate_md: bytes, contract_src: bytes) -> bytes`
Recomputes the deterministic BLAKE3 contract digest of `(plate_md, contract_src)` and compares it
against `blake3 = <hex>` in `lock_txt`. Returns `"\x00"` if up to date, or `"\x01<reason>"` on drift.
- Returns `len(result) >= 1`

| lock_txt | plate_md | contract_src | returns |
| --- | --- | --- | --- |
| "" | "a" | "b" | "\x01missing blake3 entry in lock file" |

### `gen_http_companion_from_openapi(openapi_json: bytes, base_url: bytes) -> bytes`
Parses an OpenAPI 3.1 JSON document's `"paths"` object and renders a runnable `.http` companion
file (VS Code REST Client / JetBrains HTTP Client / `hurl`) covering every declared route.
- Returns `len(result) >= 32`
