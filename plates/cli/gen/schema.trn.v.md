# cli/gen/schema

Event / Payload Schema flavor spoke for `terrane gen schema`. Auto-detects and parses:
1. **JSON Schema** (`title`, `properties`, `required`, `minimum`/`maximum`, `minLength`/`maxLength`, and `x-cel-validations` / `x-kubernetes-validations` CEL rules via `std/cel/ast`)
2. **Apache Avro** (`"type": "record"`, `"name"`, `"fields"`, primitive & nullable union types `["null", "string"]`)
3. **XML Schema (XSD) & WSDL** (`<xs:complexType>`/`<xsd:complexType>`, `<xs:element>`, `<wsdl:operation>` — structurally rejecting `<!DOCTYPE` and `<!ENTITY` fail-closed for XXE safety)

Lowers directly into canonical `BDY1` Boundary IR (`cli/gen/ir`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/json` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Behavior

### `parse_schema_to_ir(schema_src: bytes, plate_name: bytes) -> bytes`
Auto-detects JSON Schema, Apache Avro, or XSD/WSDL and lowers into `[0x00][BDY1_ir...]` or
`[0x01][err_msg]`. Rejects empty/malformed documents, XXE `<!DOCTYPE`/`<!ENTITY` payloads, and
invalid CEL validation rules.
- Returns `len(result) >= 1`

| schema_src | plate_name | returns |
| --- | --- | --- |
| "" | "events_ev" | "\x01empty schema document" |
| "<!DOCTYPE foo [<!ENTITY xxe SYSTEM \"file:///etc/passwd\">]><xs:schema/>" | "events_ev" | "\x01XML DOCTYPE/ENTITY declarations are disallowed (XXE guard)" |
| "{\"title\":\"Order\",\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"}},\"x-cel-validations\":[{\"rule\":\"self.id >=\"}]}" | "events_ev" | "\x01invalid CEL rule in x-cel-validations" |
