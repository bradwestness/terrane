# compiler/tokens/ir_tokens

Pure zero-allocation Terrane IR keyword hash constants (53-bit polynomial rolling hash `h = (h * 131 + byte) & 0x001F_FFFF_FFFF_FFFF` seeded at `5381`) and signed decimal/hexadecimal integer literal helpers shared across compiler passes via `(use compiler/tokens/ir_tokens as tok)`.

## Constants
- `MASK_U32 = 4294967295`
- `HASH_MASK = 9007199254740991`
- `H_MODULE = 177746945847461`
- `H_FN = 92356813`
- `H_GHOST_FN = 1874660265689645`
- `H_CONST = 207625640745202`
- `H_STRUCT = 177979926757082`
- `H_ENUM = 1584933035238`
- `H_FIELD = 207626510601037`
- `H_VARIANT = 5315400597813148`
- `H_PARAMS = 177858592447719`
- `H_EFF = 12098724396`
- `H_REQ = 12098947369`
- `H_ENS = 12098725457`
- `H_RET = 12098947372`
- `H_BODY = 1584926305911`
- `H_VAL = 12099015484`
- `H_MV = 92357738`
- `H_MUT = 12098863663`
- `H_REF = 12098947358`
- `H_LET = 12098844406`
- `H_LET_MUT = 5265016351054723`
- `H_SET = 12098964533`
- `H_SET_FIELD = 5358948269888168`
- `H_DO = 92356552`
- `H_ASSERT = 177285203418923`
- `H_LEMMA = 207628268745615`
- `H_BREAK = 207625352832738`
- `H_CONTINUE = 8268948115378000`
- `H_IF = 92357198`
- `H_THEN = 1584966651542`
- `H_ELIF = 1584932999337`
- `H_ELSE = 1584933000646`
- `H_WHILE = 207631514920248`
- `H_FOR = 12098742748`
- `H_LOOP = 1584948788253`
- `H_INV = 12098794104`
- `H_DECREASES = 1357405092102696`
- `H_MATCH = 207628554371996`
- `H_SWITCH = 177980790006853`
- `H_CASE = 1584928315693`
- `H_DEFAULT = 5224580927533872`
- `H_SCOPE = 207630325783599`
- `H_ARENA_SCOPE = 1763877732144027`
- `H_JOIN = 1584944291283`
- `H_RACE = 1584962034962`
- `H_CALL = 1584928314783`
- `H_NEW = 12098878731`
- `H_GET = 12098758601`
- `H_MAKE = 1584950795555`
- `H_IS = 92357211`
- `H_TAG = 12098981157`
- `H_SELECT = 177975495495145`
- `H_TRUE = 1584966825239`
- `H_FALSE = 207626492737354`
- `H_UNIT = 1584969003129`
- `H_I64 = 12098786702`
- `H_I32 = 12098786307`
- `H_BOOL = 1584926307339`
- `H_F64 = 12098735219`
- `H_BUF = 12098674878`
- `H_BYTES = 207625368827322`
- `H_OLD = 12098896790`
- `H_FORALL = 177476920549965`
- `H_HOST = 1584939796417`
- `H_ADD = 12098655488`
- `H_SUB = 12098966611`
- `H_MUL = 12098863655`
- `H_DIV = 12098707644`
- `H_REM = 12098947365`
- `H_NEG = 12098878715`
- `H_NOT = 12098880038`
- `H_AND = 12098656798`
- `H_OR = 92357996`
- `H_IMPLIES = 5250162098693846`
- `H_EQ = 92356685`
- `H_NE = 92357852`
- `H_LT = 92357605`
- `H_LE = 92357590`
- `H_GT = 92356950`
- `H_GE = 92356935`
- `H_BAND = 1584926066946`
- `H_BOR = 12098674104`
- `H_BXOR = 1584926461794`
- `H_SHL = 12098964918`
- `H_SHR = 12098964924`
- `H_SHR_S = 207630337073324`
- `H_SHR_U = 207630337073326`
- `H_LEN = 12098844400`
- `H_LOAD = 1584948786407`
- `H_LOAD_U8 = 5265396561452875`
- `H_STORE = 207630364001408`
- `H_STORE_U8 = 872859103270382`
- `H_ALLOC = 207625044966224`
- `H_ALLOC_BYTES = 2609150679696376`
- `H_COPY_BYTES = 5350554302160622`
- `H_SUBSLICE_BYTES = 2253870253162655`
- `H_SUBSLICE_BUF = 299304087491771`
- `H_UNDERSCORE = 705006`

## Behavior

### `hash_slice(src: bytes, start: int, length: int) -> int`

Computes the canonical 53-bit positive polynomial rolling hash over `src[start..start+length]`, returning `0` on out-of-bounds slices.

- Returns `0 <= result <= 9007199254740991`

| src | start | length | returns |
| --- | --- | --- | --- |
| "switch" | 0 | 6 | 177980790006853 |
| "default" | 0 | 7 | 5224580927533872 |
| "if" | 0 | 2 | 92357198 |
| "ab" | 5 | 1 | 0 |

### `is_int_literal(src: bytes, start: int, length: int) -> bool`

Returns `true` if `src[start..start+length]` starts like a signed decimal or `0x` hexadecimal integer literal.

| src | start | length | returns |
| --- | --- | --- | --- |
| "42" | 0 | 2 | true |
| "-7" | 0 | 2 | true |
| "0xFF" | 0 | 4 | true |
| "-" | 0 | 1 | false |
| "abc" | 0 | 3 | false |

### `parse_int(src: bytes, start: int, length: int) -> int`

Parses an optional-sign decimal or `0x`/`0X` hexadecimal integer literal (ignoring `_` separators) from `src[start..start+length]`, returning `0` on out-of-bounds slices.

| src | start | length | returns |
| --- | --- | --- | --- |
| "0" | 0 | 1 | 0 |
| "42" | 0 | 2 | 42 |
| "-19" | 0 | 3 | -19 |
| "0x1_A" | 0 | 5 | 26 |
| "-0x10" | 0 | 5 | -16 |
