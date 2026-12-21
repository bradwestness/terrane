# compiler/spec_values

Parses VerifiedMark (`.trn.v.md`) table rows, top-level comma lists, and typed scenario value literals (`int`, `bool`, `unit`, `bytes`/`string`, `buf`, `struct`, `enum`, `@file(...)`, and constant identifiers) into compact TLV streams, and evaluates deterministic property fuzz ranges and pure S-expression oracles.

## Constants
- `STATUS_ERR = 0`
- `STATUS_OK = 1`
- `TAG_INT = 1`
- `TAG_BOOL = 2`
- `TAG_UNIT = 3`
- `TAG_BYTES = 4`
- `TAG_BUF = 5`
- `TAG_STRUCT = 6`
- `TAG_ENUM = 7`
- `TAG_IDENT = 8`
- `TAG_FILE = 9`

## Limits
- Wasm size: <= 36 KB
- Memory: <= 256 KB

## Behavior

### `split_table_row(line: bytes) -> bytes`

Splits a Markdown table row `| a | b | c |` into trimmed cell strings while respecting double-quoted strings, `\"`/`\|`/`\\` escapes, backticks, and nested `()`, `[]`, `{}` delimiters. Returns `[0x01][u32_le count]([u32_le len][bytes])*` on success, or `[0x00][utf8 error]` on syntax error.

- Param `line`: Raw Markdown table line bytes.

- Returns `len(result) > 0`

| line | returns |
| --- | --- |
| "| a | b |" | b"\x01\x02\x00\x00\x00\x01\x00\x00\x00a\x01\x00\x00\x00b" |
| "| \"a|b\" | c\\|d |" | b"\x01\x02\x00\x00\x00\x05\x00\x00\x00\"a|b\"\x03\x00\x00\x00c|d" |
| "| `x|y` | [1, 2] |" | b"\x01\x02\x00\x00\x00\x05\x00\x00\x00`x|y`\x06\x00\x00\x00[1, 2]" |
| "| 'a|b' | '{\"k\":1}' |" | b"\x01\x02\x00\x00\x00\x05\x00\x00\x00'a|b'\x09\x00\x00\x00'{\"k\":1}'" |
| "| \"unterminated |" | b"\x00unterminated string literal in table row" |
| "| `unterminated |" | b"\x00unterminated backtick span in table row" |

### `split_top_level(src: bytes, delim: int, keep_empty_tail: bool) -> bytes`

Splits `src` on ASCII byte `delim` at nesting depth 0 outside `"..."` strings and nested `()`, `[]`, `{}` delimiters, trimming ASCII whitespace from each item. Returns `[0x01][u32_le count]([u32_le len][bytes])*` on success, or `[0x00][utf8 error]` on syntax error.

- Param `src`: Input UTF-8 bytes to split.
- Param `delim`: ASCII delimiter byte (`0..=127`, e.g. `44` for `,`).
- Param `keep_empty_tail`: Whether to retain an empty trailing item after a final delimiter.

- Given `0 <= delim <= 127`
- Returns `len(result) > 0`

| src | delim | keep_empty_tail | returns |
| --- | --- | --- | --- |
| "1, 2, 3" | 44 | false | b"\x01\x03\x00\x00\x00\x01\x00\x00\x001\x01\x00\x00\x002\x01\x00\x00\x003" |
| "a(1, 2), \"x,y\"" | 44 | false | b"\x01\x02\x00\x00\x00\x07\x00\x00\x00a(1, 2)\x05\x00\x00\x00\"x,y\"" |
| "'{\"a\":1,\"b\":2}', 42" | 44 | false | b"\x01\x02\x00\x00\x00\x0f\x00\x00\x00'{\"a\":1,\"b\":2}'\x02\x00\x00\x0042" |
| "1, " | 44 | false | b"\x01\x01\x00\x00\x00\x01\x00\x00\x001" |
| "1, " | 44 | true | b"\x01\x02\x00\x00\x00\x01\x00\x00\x001\x00\x00\x00\x00" |
| "\"abc" | 44 | false | b"\x00unterminated string literal in value" |
| "(1, 2" | 44 | false | b"\x00unbalanced delimiters in value" |
| "(1, 2], 3" | 44 | false | b"\x00unbalanced delimiters in value" |

### `parse_int_val(raw: bytes) -> buf`

Strips outer whitespace and matching backticks and parses a signed 64-bit decimal (allowing `_` and `,`) or `0x`/`0X` hexadecimal (allowing `_`) integer literal. Returns `[1, value]` on success or `[0, 0]` on invalid syntax or overflow.

- Param `raw`: Raw integer token bytes.

- Returns `len(result) == 2`

| raw | returns |
| --- | --- |
| "42" | [1, 42] |
| "-1_000,000" | [1, -1000000] |
| "`0xFF`" | [1, 255] |
| "-0x10" | [1, -16] |
| "9223372036854775807" | [1, 9223372036854775807] |
| "-9223372036854775808" | [1, -9223372036854775808] |
| "9223372036854775808" | [0, 0] |
| "-9223372036854775809" | [0, 0] |
| "0x1_0000_0000_0000_0000" | [0, 0] |
| "0x" | [0, 0] |
| "abc" | [0, 0] |

### `parse_value_tlv(raw: bytes) -> bytes`

Parses a single `.trn.v.md` typed scenario value (`@file("rel/path")`, `"..."`, `'...'` single-quoted UTF-8, `b"..."`, `[...]`, `true`, `false`, `unit`, signed 64-bit decimal/hex int, `Struct { k: v }`, `Variant(v...)`, or constant/unit-variant identifier) into `[0x01]<tlv>` or `[0x00]<utf8 error>`.

- Param `raw`: Raw `.trn.v.md` value cell or case-field bytes.

- Returns `len(result) > 0`

| raw | returns |
| --- | --- |
| "42" | b"\x01\x01\x2a\x00\x00\x00\x00\x00\x00\x00" |
| "true" | b"\x01\x02\x01" |
| "false" | b"\x01\x02\x00" |
| "unit" | b"\x01\x03" |
| "\"hi\\n\\x41\"" | b"\x01\x04\x00\x04\x00\x00\x00hi\nA" |
| "'{\"id\":\"ord-1\"}'" | b"\x01\x04\x00\x0e\x00\x00\x00{\"id\":\"ord-1\"}" |
| "'it\\'s ok'" | b"\x01\x04\x00\x07\x00\x00\x00it's ok" |
| "\"a\" \"b\"" | b"\x00unterminated string literal in table cell" |
| "b\"\\x00\\xff\"" | b"\x01\x04\x01\x02\x00\x00\x00\x00\xff" |
| "MAX_N" | b"\x01\x08\x05\x00\x00\x00MAX_N" |
| "[1, MAX]" | b"\x01\x05\x02\x00\x00\x00\x01\x01\x00\x00\x00\x00\x00\x00\x00\x08\x03\x00\x00\x00MAX" |
| "Point { x: 1 }" | b"\x01\x06\x05\x00\x00\x00Point\x01\x00\x00\x00\x01\x00\x00\x00x\x01\x01\x00\x00\x00\x00\x00\x00\x00" |
| "Ok(7)" | b"\x01\x07\x02\x00\x00\x00Ok\x01\x00\x00\x00\x01\x07\x00\x00\x00\x00\x00\x00\x00" |
| "Some(" | b"\x00unclosed '(' in enum value" |
| "@file(\"a/b.txt\")" | b"\x01\x09\x07\x00\x00\x00a/b.txt" |
| "@file(\"a.txt\") + @file(\"b.txt\")" | b"\x00unterminated string literal in table cell" |
| "@file(\"../secret.txt\")" | b"\x00@file path must be a safe relative path without '..'" |
| "@file(\"/etc/passwd\")" | b"\x00@file path must be a safe relative path without '..'" |
| "" | b"\x00empty value cell in example table" |

### `eval_oracle_sexpr(expr: bytes, var_name: bytes, var_val: int) -> bytes`

Evaluates a canonical Terrane prefix S-expression property oracle with single bound integer variable `var_name = var_val` and exact checked 64-bit signed arithmetic. Returns `[0x01][i64_le value]` on success or `[0x00][utf8 error]` on failure.

- Param `expr`: Canonical prefix S-expression bytes (e.g. `"(add (mul x 2) 1)"`).
- Param `var_name`: Bound fuzz variable name.
- Param `var_val`: Signed 64-bit value bound to `var_name`.

- Returns `len(result) > 0`

| expr | var_name | var_val | returns |
| --- | --- | --- | --- |
| "(add (mul x 2) 1)" | "x" | 5 | b"\x01\x0b\x00\x00\x00\x00\x00\x00\x00" |
| "(select (gt x 0) x (neg x))" | "x" | -7 | b"\x01\x07\x00\x00\x00\x00\x00\x00\x00" |
| "(select true 42 \"a) b\")" | "x" | 0 | b"\x01\x2a\x00\x00\x00\x00\x00\x00\x00" |
| "(select false (call f \"a) b\") 42)" | "x" | 0 | b"\x01\x2a\x00\x00\x00\x00\x00\x00\x00" |
| "(i32 -4)" | "x" | 0 | b"\x01\xfc\xff\xff\xff\xff\xff\xff\xff" |
| "(div x 0)" | "x" | 5 | b"\x00division by zero in property oracle" |
| "(add x 1)" | "x" | 9223372036854775807 | b"\x00integer overflow in '+'" |
| "(gt x 0)" | "x" | 5 | b"\x00expected integer oracle value, got bool" |
| "y" | "x" | 5 | b"\x00unbound variable in property expression" |

### `sample_range(lo: int, hi: int, count: int, seed: int) -> buf`

Generates deterministic range boundary samples (`lo`, `hi` if `hi != lo`) followed by `count` xorshift64* pseudo-random samples uniformly in `[lo, hi]`.

- Param `lo`: Inclusive lower bound.
- Param `hi`: Inclusive upper bound (`lo <= hi`).
- Param `count`: Number of pseudo-random samples to append (`0..=100000`).
- Param `seed`: 64-bit PRNG seed (`0` uses the golden-ratio default seed).

- Given `lo <= hi`
- Given `0 <= count <= 100000`
- Returns `len(result) == (if lo == hi { 1 + count } else { 2 + count })`

| lo | hi | count | seed | returns |
| --- | --- | --- | --- | --- |
| 5 | 5 | 3 | 1 | [5, 5, 5, 5] |
| 0 | 10 | 0 | 1 | [0, 10] |
| -10 | 10 | 0 | 0 | [-10, 10] |
| 0 | 100 | 3 | 1 | [0, 100, 70, 97, 69] |

### `parse_contract_bullet(bullet: bytes) -> bytes`

Classifies a canonical `.trn.v.md` contract bullet into `[1, 1, expr...]` (`Given`), `[1, 2, expr...]` (`Returns` or `When <cond>, returns <post>`, prepending `result ` when starting with a comparison operator), or `[1, 3, u32_le name_len, name..., u32_le desc_len, desc...]` (`Param`), returning `[0, utf8 error]` on invalid, retired, or empty input.

- Returns `len(result) > 0`

| bullet | returns |
| --- | --- |
| "Given `x >= 0`" | b"\x01\x01x >= 0" |
| "Returns `result >= 0`" | b"\x01\x02result >= 0" |
| "Returns `>= 0`" | b"\x01\x02result >= 0" |
| "When `x > 0`, returns `result > 0`" | b"\x01\x02(x > 0) implies (result > 0)" |
| "When `tag(s) >= 3`, returns `result is Rejected`" | b"\x01\x02(tag(s) >= 3) implies (result is Rejected)" |
| "When `x > 0`, returns `>= 0`" | b"\x01\x02(x > 0) implies (result >= 0)" |
| "Param `x`: non-negative input" | b"\x01\x03\x01\x00\x00\x00x\x12\x00\x00\x00non-negative input" |
| "Then `>= 0`" | b"\x00unrecognized contract bullet" |
| "Always returns `result == x`" | b"\x00unrecognized contract bullet" |
| "Assumes `x > 0`" | b"\x00unrecognized contract bullet" |
| "Guarantees `result >= 0`" | b"\x00unrecognized contract bullet" |
| "Always `result == 0`" | b"\x00unrecognized contract bullet" |
| "Parameter `x`: legacy" | b"\x00unrecognized contract bullet" |
| "Bogus directive" | b"\x00unrecognized contract bullet" |

### `parse_table_header(row: bytes, params_tlv: bytes) -> bytes`

Splits a Markdown example table header row and validates columns against the enclosing export's parameter list (`[u32_le count]([u32_le len][name])*`), returning `[1, u32_le col_count, (kind: u8, param_idx: u16_le)*]` (`1=Param`, `2=Returns`, `3=Stdout`, `4=Seed`, `5=Stdin`, `6=Stderr`) or `[0, utf8 error]`.

- Returns `len(result) > 0`

| row | params_tlv | returns |
| --- | --- | --- |
| "| a | b | returns |" | b"\x02\x00\x00\x00\x01\x00\x00\x00a\x01\x00\x00\x00b" | b"\x01\x03\x00\x00\x00\x01\x00\x00\x01\x01\x00\x02\x00\x00" |
| "| a | stdout | seed |" | b"\x01\x00\x00\x00\x01\x00\x00\x00a" | b"\x01\x03\x00\x00\x00\x01\x00\x00\x03\x00\x00\x04\x00\x00" |
| "| a | stdin | returns | stderr |" | b"\x01\x00\x00\x00\x01\x00\x00\x00a" | b"\x01\x04\x00\x00\x00\x01\x00\x00\x05\x00\x00\x02\x00\x00\x06\x00\x00" |

### `parse_simulate_heading(heading: bytes, consts_tlv: bytes) -> bytes`

Parses a `Simulate (<N> seeds[, seed_start: <S>])` heading with integer constant lookup (`[u32_le count]([u16_le len][name][i64_le val])*`), returning `[1, u32_le seeds, u64_le seed_start]` or `[0, utf8 error]`.

- Returns `len(result) > 0`

| heading | consts_tlv | returns |
| --- | --- | --- |
| "Simulate (25 seeds)" | b"\x00\x00\x00\x00" | b"\x01\x19\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00" |
| "Simulate (10 seeds, seed_start: 7)" | b"\x00\x00\x00\x00" | b"\x01\x0a\x00\x00\x00\x07\x00\x00\x00\x00\x00\x00\x00" |

### `parse_simulate_bullet(bullet: bytes, expected_callee: bytes) -> bytes`

Splits a canonical single-backtick `Simulate` rule bullet `` `fn(args...) <op> expected` `` on its top-level comparison operator, verifies `callee == expected_callee`, splits top-level comma arguments, and returns `[1, op_tag: u8, u32_le argc, ([u32_le len][arg])*, u32_le rhs_len, rhs]` or `[0, utf8 error]`.

- Returns `len(result) > 0`

| bullet | expected_callee | returns |
| --- | --- | --- |
| "`run(1, 2) >= 0`" | "run" | b"\x01\x06\x02\x00\x00\x00\x01\x00\x00\x001\x01\x00\x00\x002\x01\x00\x00\x000" |
| "`run(1, 2)` >= `0`" | "run" | b"\x00Simulate rule must be wrapped in single backticks '`fn(args...) <op> expected`'" |

### `parse_sm_bullet(bullet: bytes) -> bytes`

Parses a `State Machine` metadata bullet (`- Terminal check: <fn>`, `- Accepted: <Variant>`, `- Rejected: <Variant>`, or `- Verify: <fn>`), returning `[1, kind: u8, ident...]` (`1=terminal_check`, `2=accepted`, `3=rejected`, `4=verify`) or `[0, utf8 error]`.

- Returns `len(result) > 0`

| bullet | returns |
| --- | --- |
| "Terminal check: `is_done`" | b"\x01\x01is_done" |
| "Accepted: Ok" | b"\x01\x02Ok" |
| "Rejected: Err" | b"\x01\x03Err" |
| "Verify: `step_order`" | b"\x01\x04step_order" |

### `validate_sm_transitions(param_count: int, has_diagram: bool, terms_tlv: bytes, edges_tlv: bytes) -> bytes`

Validates a `### State Machine` block (diagram present, 2-parameter signature, comma-split event expansion, duplicate/nondeterministic `(from, event)` rejection, and terminal-state outgoing-edge rejection), returning `[1, u32_le count, ([u32_le fl][from][u32_le el][event][u32_le tl][to])*]` or `[0, utf8 error]`.

- Returns `len(result) > 0`

| param_count | has_diagram | terms_tlv | edges_tlv | returns |
| --- | --- | --- | --- | --- |
| 2 | true | b"\x01\x00\x00\x00\x04\x00\x00\x00Done" | b"\x01\x00\x00\x00\x04\x00\x00\x00Open\x04\x00\x00\x00Done\x05\x00\x00\x00Close" | b"\x01\x01\x00\x00\x00\x04\x00\x00\x00Open\x05\x00\x00\x00Close\x04\x00\x00\x00Done" |
