# ext/cel/http

Declarative, fail-closed HTTP ABAC/RBAC policy evaluator (`Only: alloc`) built on `ext/cel/eval`
and `std/json/builder`. Builds a canonical JSON request context (`method`, `path`, lowercased
`headers`, and `auth.{sub,role}`) and evaluates CEL access-control policies under a bounded step
budget.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` declarative HTTP authorization (`eval_http_policy`, fail-closed on syntax/type error). In Pave apps, prefer `ext/pave/guard::require_cel_policy`.

## Behavior

### `build_http_context_json(method: bytes, path: bytes, headers: bytes, auth_sub: bytes, auth_role: bytes) -> bytes`
Builds an RFC 8259 JSON context object `{"method":...,"path":...,"headers":{...},"auth":{"sub":...,"role":...}}`
with ASCII-lowercased header names.
- Returns `len(result) >= 2`

| method | path | headers | auth_sub | auth_role | returns |
| --- | --- | --- | --- | --- | --- |
| "GET" | "/health" | "X-Env: prod\n" | "u1" | "admin" | "{\"method\":\"GET\",\"path\":\"/health\",\"headers\":{\"x-env\":\"prod\"},\"auth\":{\"sub\":\"u1\",\"role\":\"admin\"}}" |

### `eval_http_policy(policy_cel: bytes, method: bytes, path: bytes, headers: bytes, auth_sub: bytes, auth_role: bytes) -> bool`
Evaluates `policy_cel` against the HTTP request context. Fails closed (`false`) on syntax errors,
runtime errors, budget exhaustion, or non-boolean results.

| policy_cel | method | path | headers | auth_sub | auth_role | returns |
| --- | --- | --- | --- | --- | --- | --- |
| "auth.role == 'admin' || (method == 'GET' && path.startsWith('/public/'))" | "DELETE" | "/users/1" | "" | "u1" | "admin" | true |
| "auth.role == 'admin' || (method == 'GET' && path.startsWith('/public/'))" | "GET" | "/public/docs" | "" | "" | "anon" | true |
| "auth.role == 'admin' || (method == 'GET' && path.startsWith('/public/'))" | "DELETE" | "/users/1" | "" | "u2" | "member" | false |
| "headers['x-tenant'] == 'acme'" | "GET" | "/api" | "X-Tenant: acme\n" | "u1" | "user" | true |
| "bad syntax ++" | "GET" | "/" | "" | "" | "" | false |
