# ext/graphql/core

Bounded GraphQL SDL validator, gated `__schema` introspection builder, selection-set + argument
parser with Z3-proved depth and complexity ceilings, and `ext/query/plan::QueryPlan` lowering
(`Only: alloc`). Ensures GraphQL queries project only requested SQL columns and fail closed on
excessive nesting, node count, malformed syntax, or disabled introspection.

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)
- `ext/query` (allow: `alloc`)

## Constants
- `DEFAULT_MAX_DEPTH = 6`
- `DEFAULT_MAX_NODES = 64`
- `MAX_DEPTH_HARD = 16`
- `MAX_NODES_HARD = 256`

## Limits
- Wasm size: <= 64 KB
- Memory: <= 4 MB
- Fuel: <= 10,000,000
- Max fn params: <= 10
- Max fn branches: <= 35
- Max file lines: <= 500
- Overflow: checked

## Guidance
- Keep your public GraphQL contract in a top-level `schema.graphql` SDL file, validate it at startup with `sdl_validate`, and lower client queries via `parse_graphql_query` + `gql_to_query_plan` -> `ext/query/plan::plan_to_sql` so the database never over-fetches unselected columns.
- Pass `allow_introspection = false` in production unless clients explicitly require live `__schema` discovery.

## Behavior

### `parse_graphql_query(query: bytes, variables_json: bytes, max_depth: int, max_nodes: int) -> ParsedGqlQuery`
Parses a GraphQL query/mutation document under hard depth (`<= min(max_depth, MAX_DEPTH_HARD)`)
and selection-node (`<= min(max_nodes, MAX_NODES_HARD)`) caps, extracting operation kind
(`"query"`/`"mutation"`), root field, leaf `select_csv` (resolving aliases), `where`/`filter` CEL
expression (with `$var` lookup in `variables_json`), `orderBy`/`sort`, `limit`/`first`,
`offset`/`skip`, mutation `args_json` (`input: { ... }`, `input: $var`, or scalar key/value args),
nested `expand` relations, and `__schema`/`__type` introspection detection.
- Returns `0 <= result.depth <= MAX_DEPTH_HARD and 0 <= result.nodes <= MAX_NODES_HARD`

### `gql_is_mutation(q: ParsedGqlQuery) -> bool`
Returns `true` iff `q.ok` is `true` and `q.op_kind == "mutation"`.
- Returns `result == false or q.ok == true`
- Unchecked: `compares q.op_kind bytes against "mutation"; covered by graphql_suite::test_gql_mutations_and_auth`

### `gql_to_query_plan(q: ParsedGqlQuery, default_limit: int, max_limit: int) -> ext/query/plan::QueryPlan`
Lowers a parsed `ParsedGqlQuery` into a clamped `ext/query/plan::QueryPlan` ready for SQL
compilation (`plan_to_sql`) or in-memory JSON evaluation (`plan_eval_json_array`).
- Returns `1 <= result.limit <= 1000 and result.offset >= 0`

### `gql_ok_json(root_field: bytes, raw_value_json: bytes) -> bytes`
Wraps raw JSON value `raw_value_json` in a canonical GraphQL envelope
`{"data":{"<root_field>":<raw_value_json>}}`.
- Returns `len(result) >= 1`

| root_field | raw_value_json | returns |
| --- | --- | --- |
| "orders" | "[]" | "{\"data\":{\"orders\":[]}}" |

### `gql_error_json(message: bytes) -> bytes`
Formats a canonical GraphQL errors envelope `{"errors":[{"message":"<escaped>"}]}`.
- Returns `len(result) >= 1`

| message | returns |
| --- | --- |
| "depth exceeded" | "{\"errors\":[{\"message\":\"depth exceeded\"}]}" |
