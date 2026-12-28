# ext/odata/core

OData v4 `$filter` -> canonical `CEL1` translator (`odata_filter_to_cel`), system query option
parser (`$select`, `$filter`, `$orderby`, `$top`, `$skip`, `$count`, `$expand`) lowering into
`ext/query/plan::QueryPlan`, and canonical OData v4 JSON collection/error envelope formatters
(`Only: alloc`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/query` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Translate OData v4 `$filter` expressions through `odata_filter_to_cel` (validated by `std/cel/ast::cel_is_valid_expr`) and compile via `parse_odata_query` -> `ext/query/plan::plan_to_sql` so SQL selects only `$select` columns with zero injection risk.

## Behavior

### `odata_filter_to_cel(odata_filter: bytes) -> bytes`
Translates an OData v4 `$filter` expression (`eq`, `ne`, `gt`, `ge`, `lt`, `le`, `and`, `or`,
`not`, `contains(f,'s')`, `startswith(f,'s')`, `endswith(f,'s')`) into a validated canonical CEL
expression, returning `"\x00" + cel_expr` on success or `"\x01<reason>"` on error.
- Returns `len(result) >= 1`

| odata_filter | returns |
| --- | --- |
| "total_cents ge 500 and status eq 'paid'" | "\x00total_cents >= 500 && status == 'paid'" |
| "startswith(customer, 'Ac')" | "\x00customer.startsWith('Ac')" |
| "contains(customer, 'me') and not active eq false" | "\x00customer.contains('me') && ! active == false" |
| "" | "\x00" |
| "bad === oops" | "\x01invalid OData $filter expression" |

### `odata_filter_is_ok(compiled: bytes) -> bool`
Returns `true` iff `compiled` succeeded (`compiled[0] == 0`).

| compiled | returns |
| --- | --- |
| "\x00a == 1" | true |
| "\x01bad" | false |

### `odata_filter_cel(compiled: bytes) -> bytes`
Extracts the translated CEL expression from a successful `odata_filter_to_cel` result, or `""`.

| compiled | returns |
| --- | --- |
| "\x00a == 1" | "a == 1" |
| "\x01bad" | "" |

### `odata_filter_error(compiled: bytes) -> bytes`
Extracts the error reason from a failed `odata_filter_to_cel` result, or `""` on success.

| compiled | returns |
| --- | --- |
| "\x01bad filter" | "bad filter" |
| "\x00ok" | "" |

### `parse_odata_query(entity_set: bytes, raw_query: bytes, default_select_csv: bytes, default_limit: int, max_limit: int) -> ext/query/plan::QueryPlan`
Parses OData v4 system query options (`$select`, `$filter`, `$orderby`, `$top`, `$skip`, `$count`,
`$expand`) from `raw_query` into a clamped `ext/query/plan::QueryPlan`. Invalid `$filter`
expressions lower to a fail-closed sentinel that downstream `plan_to_sql` rejects.
- Returns `1 <= result.limit <= 1000 and result.offset >= 0`

### `odata_collection_json(service_root: bytes, entity_set: bytes, select_csv: bytes, rows_json: bytes, include_count: bool, total_count: int) -> bytes`
Formats a canonical OData v4 JSON collection payload with `@odata.context`, optional
`@odata.count`, and `value`.
- Returns `len(result) >= 1`

### `odata_error_json(code: bytes, message: bytes) -> bytes`
Formats a canonical OData v4 JSON error payload `{"error":{"code":"...","message":"..."}}`.
- Returns `len(result) >= 1`

| code | message | returns |
| --- | --- | --- |
| "BadRequest" | "invalid $filter" | "{\"error\":{\"code\":\"BadRequest\",\"message\":\"invalid $filter\"}}" |

### `odata_parse_entity_path(path: bytes, base_path: bytes) -> ODataEntityPath`
Parses an OData v4 entity-set or entity-key path such as `/odata/Orders`,
`/odata/Orders('PO-1001')` (unescaping OData `''` -> `'`), or `/odata/Notes(42)`.
- Returns `result.ok == false or len(result.entity_set) >= 1`

### `odata_key_filter_cel(key_col: bytes, ep: ODataEntityPath) -> bytes`
Builds a canonical `CEL1`-validated equality filter for an entity-key `ODataEntityPath`
(e.g. `order_id == 'PO-1001'` or `id == 42`), or `""` if `ep` has no valid key.
- Unchecked: `formats and CEL-validates key equality filter from ODataEntityPath; covered by odata_suite::test_odata_entity_keys_writes_and_rls`
