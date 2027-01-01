# ext/cel/eval

Bounded, pure-allocation (`Only: alloc`) CEL evaluator directly over RFC 8259 JSON documents
(`std/json/parser` + `std/cel/ast`). Supports scalars, lists, maps, short-circuit `&&`/`||`/`?:`,
checked integer arithmetic, string/list concatenation, `in`, `has(a.b)`, `size`, `startsWith`,
`endsWith`, `contains`, `int`/`string`/`bool` conversions, `self` binding, and all five standard
comprehension macros (`all`, `exists`, `exists_one`, `filter`, `map`) under a strict step budget.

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
- Pure `Only: alloc` bounded-step CEL evaluator over JSON (`eval_json_bool`, `eval_json_i64`, `eval_json_str`). Safe for user-supplied business rules and policy expressions without Turing-complete loops.

## Behavior

### `compile_cel(expr: bytes) -> bytes`
Parses and validates a CEL expression once into `"\x00" + CEL1_ast` for amortized reuse across
multiple rows/items via `eval_ast_json` / `eval_ast_bool`, or `"\x01<reason>"` on parse error.
- Returns `len(result) >= 1`

| expr | returns |
| --- | --- |
| "" | "\x01empty CEL expression" |

### `eval_ast_json(ast: bytes, json_doc: bytes, max_steps: int) -> bytes`
Evaluates a validated `CEL1` AST `ast` against JSON activation `json_doc` within `max_steps`
evaluation steps (`1..=100000`). Returns `"\x00" + json_value` on success, or `"\x01<reason>"`
on error or budget exhaustion.
- Returns `len(result) >= 1`

| ast | json_doc | max_steps | returns |
| --- | --- | --- | --- |
| "" | "{}" | 100 | "\x01invalid CEL1 AST" |

### `eval_ast_bool(ast: bytes, json_doc: bytes) -> int`
Evaluates a pre-compiled `CEL1` AST boolean predicate against `json_doc` (default budget `10000`
steps), returning `1` for `true`, `0` for `false`, or `-1` on evaluation error or non-boolean
result.
- Returns `-1 <= result <= 1`

| ast | json_doc | returns |
| --- | --- | --- |
| "" | "{}" | -1 |

### `eval_json(expr: bytes, json_doc: bytes) -> bytes`
Parses and evaluates CEL expression `expr` against JSON document `json_doc` (default budget
`10000` steps). Returns `"\x00" + json_value` on success or `"\x01<reason>"` on error.
- Returns `len(result) >= 1`

| expr | json_doc | returns |
| --- | --- | --- |
| "1 + 2 * 3" | "{}" | "\x007" |
| "(1 + 2) * 3" | "{}" | "\x009" |
| "user.age >= 18 && user.name.startsWith('A')" | "{\"user\":{\"age\":21,\"name\":\"Ada\"}}" | "\x00true" |
| "has(user.email) ? user.email : 'none'" | "{\"user\":{\"name\":\"Ada\"}}" | "\x00\"none\"" |
| "has(user.email) ? user.email : 'none'" | "{\"user\":{\"email\":\"a@b.c\"}}" | "\x00\"a@b.c\"" |
| "xs.all(x, x > 0)" | "{\"xs\":[1,2,3]}" | "\x00true" |
| "xs.exists(x, x == 2)" | "{\"xs\":[1,2,3]}" | "\x00true" |
| "xs.exists_one(x, x > 2)" | "{\"xs\":[1,2,3]}" | "\x00true" |
| "xs.filter(x, x > 1)" | "{\"xs\":[1,2,3]}" | "\x00[2,3]" |
| "xs.map(x, x * 10)" | "{\"xs\":[1,2]}" | "\x00[10,20]" |
| "1 / 0" | "{}" | "\x01division by zero" |

### `eval_json_bool(expr: bytes, json_doc: bytes) -> int`
Evaluates a boolean CEL predicate against `json_doc`, returning `1` for `true`, `0` for `false`,
or `-1` on parse/evaluation error or non-boolean result.
- Returns `-1 <= result <= 1`

| expr | json_doc | returns |
| --- | --- | --- |
| "total >= 100 && status in ['paid', 'shipped']" | "{\"total\":250,\"status\":\"paid\"}" | 1 |
| "total >= 100 && status in ['paid', 'shipped']" | "{\"total\":50,\"status\":\"paid\"}" | 0 |
| "123" | "{}" | -1 |

### `eval_json_i64(expr: bytes, json_doc: bytes, fallback: int) -> int`
Evaluates an integer CEL expression against `json_doc`, returning `fallback` on error or non-int.

| expr | json_doc | fallback | returns |
| --- | --- | --- | --- |
| "size(items) + 10" | "{\"items\":[1,2,3]}" | -1 | 13 |
| "bad +" | "{}" | -99 | -99 |

### `eval_json_str(expr: bytes, json_doc: bytes) -> bytes`
Evaluates a string CEL expression against `json_doc`, returning unescaped UTF-8 bytes or `""` on
error or non-string.

| expr | json_doc | returns |
| --- | --- | --- |
| "'hi ' + name" | "{\"name\":\"Brad\"}" | "hi Brad" |
| "123" | "{}" | "" |
