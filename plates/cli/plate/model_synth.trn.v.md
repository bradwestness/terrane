# cli/plate/model_synth

Compile-time declarative typed model, list, and form/query/JSON binding & validation compiler for
Plates declaring `## Models` in `_plate.trn.v.md`.

Validates `### \`ModelName\`` definitions and typed field declarations (`string`/`bytes`, `int`,
`bool`) with validation facets (`required`, `optional`, `trim`, `len: min..=max`,
`range: lo..=hi`, `email`, `url`, `one_of: a, b, c`, `default: ...`), rejecting duplicate models or
fields, invalid types, incompatible facets, or out-of-bounds defaults at compile time.

Synthesizes a verified `Only: alloc` virtual `<plate>/models` module + `.trn.v.md` spec exporting
for each declared model `M`:
- Structs `M`, `BindM { ok, value, errors }`, and struct-of-arrays typed list `MList`
- `default_M() -> M`
- `validate_M(v: M) -> FormErrors` (using `ext/pave/forms::FormErrors` when `ext/pave` is a dependency, or a compatible inline `FormErrors` otherwise)
- `bind_M_form(raw: bytes) -> BindM`, `bind_M_query(raw: bytes) -> BindM`, `bind_M_json(raw: bytes) -> BindM`
- `encode_M_json_into(v: M, j: std/json/builder::JsonBuilder) -> unit`
- `list_new_M(cap: int) -> MList`, `list_len_M(xs: MList) -> int`, `list_push_M(xs: MList, item: M) -> unit`, `list_get_M(xs: MList, idx: int) -> M`

## Dependencies
- `std` (allow: `alloc`)
- `compiler` (allow: `alloc`)

## Limits
- Wasm size: <= 96 KB
- Memory: <= 2 MB
- Fuel: <= 4,000,000
- Overflow: checked

## Behavior

### `manifest_has_models(mbuf: buf) -> bool`

Returns `true` iff parsed `_plate.trn.v.md` buffer `mbuf` declares at least one `## Models` record
(`REC_MODEL_HDR = 58` or `REC_MODEL_FIELD = 59`).

| mbuf | returns |
| --- | --- |
| [] | false |
| [0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 58, 0, 0, 0, 0, 0] | true |

### `synthesize_models_spec(ns: bytes, mraw: bytes, mbuf: buf) -> bytes`

Validates `## Models` in `(mraw, mbuf)` and returns `[0, spec_bytes...]` containing the canonical
virtual `.trn.v.md` specification for `<ns>`, or `[1, utf8_error...]` on compile-time error.

- Returns `len(result) >= 1`

### `synthesize_models_module(ns: bytes, mraw: bytes, mbuf: buf) -> bytes`

Compiles `## Models` from `(mraw, mbuf)` into a verified `Only: alloc` Terrane `.trn` module
`<ns>`. Returns `[0, module_bytes...]` on success or `[1, utf8_error...]` on error.

- Returns `len(result) >= 1`

### `model_synth_export_list(mraw: bytes, mbuf: buf) -> bytes`

Returns the NUL-delimited list of exported function names synthesized for `<plate>/models`.

| mraw | mbuf | returns |
| --- | --- | --- |
| "" | [] | "" |
| "Note\n`title: string` (required)" | [0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 58, 0, 4, 0, 0, 0, 59, 5, 31, 0, 0, 0] | b"default_Note\x00validate_Note\x00bind_Note_form\x00bind_Note_query\x00bind_Note_json\x00encode_Note_json_into\x00list_new_Note\x00list_len_Note\x00list_push_Note\x00list_get_Note\x00" |

### `models_schema_summary(mraw: bytes, mbuf: buf) -> bytes`

Returns a compact line-oriented schema summary (`M <ModelName>\n` / `F <field> <bytes|int|bool>\n`)
for downstream Tarmac view compilation (`cli/plate/view_synth`), or empty bytes if invalid/absent.

| mraw | mbuf | returns |
| --- | --- | --- |
| "" | [] | "" |
| "Note\n`title: string` (required)" | [0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 58, 0, 4, 0, 0, 0, 59, 5, 31, 0, 0, 0] | "M Note\nF title bytes\n" |
