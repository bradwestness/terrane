# ext/odata/metadata

OData v4 Service Document JSON (`odata_service_doc_json`), CSDL XML `$metadata` emitter
(`odata_csdl_metadata_xml`), and CSDL structural validator (`odata_csdl_validate`) (`Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Serve `odata_csdl_metadata_xml` (or a checked-in top-level `metadata.xml`) at `GET /odata/$metadata` so Excel, Power BI, BI tools, and code generators discover your exact typed OData v4 schema.

## Behavior

### `odata_service_doc_json(service_root: bytes, entity_sets_csv: bytes) -> bytes`
Emits an OData v4 Service Document JSON object listing each comma-separated entity set in
`entity_sets_csv`.
- Returns `len(result) >= 1`

### `odata_csdl_metadata_xml(ns: bytes, entity_set: bytes, entity_type: bytes, key_col: bytes, schema_cols: bytes) -> bytes`
Emits a complete OData v4 CSDL XML document (`<edmx:Edmx Version="4.0">...`) mapping each
`"col:type\n"` entry in `schema_cols` to `Edm.Int64`, `Edm.Boolean`, or `Edm.String`.
- Returns `len(result) >= 64`

### `odata_csdl_validate(xml: bytes) -> bool`
Returns `true` iff `xml` contains the required OData v4 EDMX envelope (`<edmx:Edmx`,
`Version="4.0"`, `<EntityContainer`, and `</edmx:Edmx>`).

| xml | returns |
| --- | --- |
| "<edmx:Edmx Version=\"4.0\"><EntityContainer Name=\"C\"/></edmx:Edmx>" | true |
| "<xml/>" | false |
| "" | false |
