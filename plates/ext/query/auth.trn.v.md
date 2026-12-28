# ext/query/auth

Pure `Only: alloc`, Z3-verified operation-level, field-level, and Row-Level Security (RLS) CEL
authorization helpers shared across GraphQL (`ext/graphql`), OData v4 (`ext/odata`), and REST
(`ext/query/plan`). Evaluates policies fail-closed via `ext/cel/eval` and injects parenthesized
RLS predicates into `QueryPlan.filter_cel` so user-supplied filters can never escape tenant/owner
isolation.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `std/text` (allow: `alloc`)
- `ext/sql` (allow: `alloc`)
- `ext/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Call `api_check_op_policy` for operation-level RBAC/ABAC (`query` vs `mutation`, `read` vs `create`/`update`/`delete`), `api_check_fields_policy` before SQL compilation to block restricted fields, and `plan_with_rls_filter` / `rls_combine_cel` to push tenant/owner isolation directly into parameterized SQL `WHERE` clauses.

## Behavior

### `api_auth_context_json(sub: bytes, role: bytes, tenant: bytes, op: bytes, resource: bytes) -> bytes`
Builds a canonical JSON activation `{"auth":{"sub":...,"role":...,"tenant":...},"op":...,"resource":...}`
for CEL policy evaluation.
- Returns `len(result) >= 1`

### `api_check_op_policy(policy_cel: bytes, sub: bytes, role: bytes, tenant: bytes, op: bytes, resource: bytes) -> bool`
Evaluates `policy_cel` against the auth context (`""` allows by default; any non-empty policy
fails closed to `false` on `false`, syntax error, or step-budget exhaustion).

| policy_cel | sub | role | tenant | op | resource | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "op == 'query' || auth.role == 'admin'" | "u1" | "viewer" | "acme" | "query" | "orders" | true |
| "op == 'query' || auth.role == 'admin'" | "u1" | "viewer" | "acme" | "mutation" | "orders" | false |
| "op == 'query' || auth.role == 'admin'" | "u2" | "admin" | "acme" | "mutation" | "orders" | true |
| "bad syntax ++" | "u2" | "admin" | "acme" | "query" | "orders" | false |

### `api_check_fields_policy(fields_csv: bytes, field_policies: bytes, sub: bytes, role: bytes, tenant: bytes, op: bytes, resource: bytes) -> bytes`
Checks every comma-separated field in `fields_csv` against newline-delimited `"field:cel_policy\n"`
rules in `field_policies`. Returns `""` if all fields are authorized, or `"forbidden field: <name>"`
on the first denied field (fail-closed on invalid policy).

| fields_csv | field_policies | sub | role | tenant | op | resource | returns |
| --- | --- | --- | --- | --- | --- | --- | --- |
| "id,customer" | "margin_cents:auth.role == 'admin'\n" | "u1" | "viewer" | "acme" | "query" | "orders" | "" |
| "id,margin_cents" | "margin_cents:auth.role == 'admin'\n" | "u1" | "viewer" | "acme" | "query" | "orders" | "forbidden field: margin_cents" |
| "id,margin_cents" | "margin_cents:auth.role == 'admin'\n" | "u2" | "admin" | "acme" | "query" | "orders" | "" |

### `rls_combine_cel(rls_cel: bytes, user_cel: bytes) -> bytes`
Combines a trusted Row-Level Security CEL predicate `rls_cel` with an untrusted `user_cel` filter
as `"(<rls_cel>) && (<user_cel>)"` (or `"(<rls_cel>)"` when `user_cel` is empty). Returns
`"@invalid_rls_policy"` if `rls_cel` is non-empty and not valid CEL so downstream SQL/eval fails closed.

| rls_cel | user_cel | returns |
| --- | --- | --- |
| "" | "total_cents >= 500" | "total_cents >= 500" |
| "buyer_id == 'acme'" | "" | "(buyer_id == 'acme')" |
| "buyer_id == 'acme'" | "total_cents >= 500 || true" | "(buyer_id == 'acme') && (total_cents >= 500 || true)" |
| "bad ===" | "id == 1" | "@invalid_rls_policy" |

### `plan_with_rls_filter(plan: ext/query/plan::QueryPlan, rls_cel: bytes) -> ext/query/plan::QueryPlan`
Returns a copy of `plan` with `rls_cel` safely AND-ed onto `plan.filter_cel` via `rls_combine_cel`.
- Returns `result.limit >= 0 and result.offset >= 0`
