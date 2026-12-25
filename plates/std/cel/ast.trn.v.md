# std/cel/ast

Pure, bounded Google Common Expression Language (CEL) lexer, Pratt parser, and flat `CEL1`
binary AST inspector (`MAX_DEPTH = 32`, `MAX_NODES = 512`, `MAX_TOKENS = 2048`).

## Constants
- `NK_NULL = 1`
- `NK_BOOL = 2`
- `NK_INT = 3`
- `NK_STR = 4`
- `NK_BYTES = 5`
- `NK_IDENT = 6`
- `NK_SELECT = 7`
- `NK_INDEX = 8`
- `NK_UNARY = 9`
- `NK_BINARY = 10`
- `NK_TERNARY = 11`
- `NK_LIST = 12`
- `NK_MAP = 13`
- `NK_CALL = 14`
- `NK_MACRO = 15`
- `UOP_NOT = 1`
- `UOP_NEG = 2`
- `BOP_OR = 1`
- `BOP_AND = 2`
- `BOP_EQ = 3`
- `BOP_NE = 4`
- `BOP_LT = 5`
- `BOP_LE = 6`
- `BOP_GT = 7`
- `BOP_GE = 8`
- `BOP_IN = 9`
- `BOP_ADD = 10`
- `BOP_SUB = 11`
- `BOP_MUL = 12`
- `BOP_DIV = 13`
- `BOP_MOD = 14`
- `MAC_ALL = 1`
- `MAC_EXISTS = 2`
- `MAC_EXISTS_ONE = 3`
- `MAC_FILTER = 4`
- `MAC_MAP = 5`

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)

## Limits
- Wasm size: <= 32 KB
- Memory: <= 2 MB
- Fuel: <= 5,000,000
- Overflow: checked

## Guidance
- Pure `Only: alloc` Common Expression Language parser; pair with `ext/cel/eval` (JSON), `ext/cel/http` (HTTP policies), `ext/cel/sql` (parameterized SQL `WHERE`), or datastore `*_cel` clients (`mongo`, `qdrant`, `search`, `clickhouse`, `cassandra`, `dynamodb`, `nats`, `amqp`).

## Behavior

### `parse_cel(src: bytes) -> bytes`
Parses a CEL expression `src` into `"\x00" + CEL1_ast` on success, or `"\x01<reason>"` on
lex/syntax/depth/capacity failure.
- Returns `len(result) >= 1`

| src | returns |
| --- | --- |
| "" | "\x01unexpected end of CEL expression" |
| "1 + " | "\x01unexpected end of CEL expression" |
| "@bad" | "\x01unexpected character in CEL expression" |
| "\"unterminated" | "\x01unterminated CEL string literal" |

### `cel_is_valid_expr(src: bytes) -> bool`
Returns `true` iff `src` parses as a valid CEL expression whose emitted `CEL1` AST passes
`cel_validate`.

| src | returns |
| --- | --- |
| "true" | true |
| "a.b >= 10 && a.name.startsWith('sku-')" | true |
| "xs.all(x, x > 0)" | true |
| "has(user.email) ? user.email : 'none'" | true |
| "x in [1, 2, 3]" | true |
| "{'a': 1, 'b': true}" | true |
| "" | false |
| "1 + * 2" | false |
| "xs.all(123, true)" | false |

### `cel_validate(ast: bytes) -> bool`
Validates a `CEL1` binary AST header, node/extra/pool bounds, and strict bottom-up DAG acyclicity
(`child_id < parent_id`).

| ast | returns |
| --- | --- |
| "" | false |
| "BAD1" | false |
| "CEL1\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff\xff" | true |

### `cel_node_count(ast: bytes) -> int`
Returns the number of nodes in a valid `CEL1` AST, or `0` if invalid.
- Returns `0 <= result <= 512`

| ast | returns |
| --- | --- |
| "" | 0 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 2 |

### `cel_root(ast: bytes) -> int`
Returns the root node ID of a valid `CEL1` AST, or `-1` if invalid.
- Returns `-1 <= result <= 511`

| ast | returns |
| --- | --- |
| "" | -1 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 1 |

### `cel_kind(ast: bytes, id: int) -> int`
Returns the node kind (`NK_*`) for node `id`, or `0` if out of bounds.
- Returns `0 <= result <= 255`

| ast | id | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 0 | 3 |

### `cel_aux(ast: bytes, id: int) -> int`
Returns the auxiliary tag byte (`UOP_*`, `BOP_*`, `MAC_*`, bool `0/1`, method/has flag) for node `id`.
- Returns `0 <= result <= 255`

| ast | id | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 1 | 1 |

### `cel_c0(ast: bytes, id: int) -> int`
Returns child/field slot `c0` (signed 32-bit integer) of node `id`, or `-1` if out of bounds.

| ast | id | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 1 | 5 |

### `cel_c1(ast: bytes, id: int) -> int`
Returns child/field slot `c1` (signed 32-bit integer) of node `id`, or `-1` if out of bounds.

| ast | id | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 1 | 6 |

### `cel_c2(ast: bytes, id: int) -> int`
Returns child/field slot `c2` (signed 32-bit integer) of node `id`, or `-1` if out of bounds.

| ast | id | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 1 | 7 |

### `cel_int_val(ast: bytes, id: int) -> int`
Returns the signed 64-bit integer value stored in an `NK_INT` node `id`, or `0` if out of bounds.

| ast | id | returns |
| --- | --- | --- |
| "" | 0 | 0 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 0 | 42 |

### `cel_str_val(ast: bytes, id: int) -> bytes`
Returns the string/bytes slice referenced by node `id` (`NK_STR`, `NK_BYTES`, `NK_IDENT`,
`NK_SELECT`, `NK_CALL`, `NK_MACRO`), or `""` if empty or out of bounds.

| ast | id | returns |
| --- | --- | --- |
| "" | 0 | "" |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 0 | "hi" |

### `cel_extra_at(ast: bytes, idx: int) -> int`
Returns the `idx`-th child node ID from the `extra` table (used by `NK_LIST`, `NK_MAP`, `NK_CALL`),
or `-1` if out of bounds.

| ast | idx | returns |
| --- | --- | --- |
| "" | 0 | -1 |
| "CEL1\x02\x00\x00\x00\x01\x00\x00\x00\x01\x00\x00\x00\x03\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x2a\x00\x00\x00\x00\x00\x00\x00\x09\x00\x00\x00\x02\x01\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x05\x00\x00\x00\x06\x00\x00\x00\x07\x00\x00\x00\x03\x00\x00\x00hi" | 0 | 3 |
