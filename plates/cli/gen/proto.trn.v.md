# cli/gen/proto

Protobuf / gRPC flavor spoke for `terrane gen client --proto`. Parses `.proto` (proto3) files
including `package`, `message` fields with exact Protobuf wire field numbers, Protovalidate
(`buf.validate`) CEL rules validated & lowered via `std/cel/ast`, and `service` `rpc` methods,
lowering directly into canonical `BDY1` Boundary IR (`cli/gen/ir`).

## Permissions
- Only: `alloc`

## Dependencies
- `std/core` (allow: `pure`)
- `std/alloc` (allow: `alloc`)
- `std/cel` (allow: `alloc`)

## Limits
- Wasm size: <= 64 KB
- Memory: <= 2 MB
- Fuel: <= 10,000,000
- Overflow: checked

## Behavior

### `parse_proto_to_ir(proto_src: bytes, plate_name: bytes) -> bytes`
Parses a `.proto` definition into `[0x00][BDY1_ir...]` or `[0x01][err_msg]`. Rejects invalid plate
names, empty schemas with no messages or services, duplicate or non-positive field numbers, and
invalid CEL syntax inside `buf.validate` rules.
- Returns `len(result) >= 1`

| proto_src | plate_name | returns |
| --- | --- | --- |
| "" | "greeter_rpc" | "\x01proto schema declares no messages or services" |
| "message Bad { int64 id = 0; }" | "greeter_rpc" | "\x01invalid or duplicate Protobuf field number" |
| "message Bad { option (buf.validate.message).cel = { expression: \"this.id >=\" }; int64 id = 1; }" | "greeter_rpc" | "\x01invalid CEL rule in buf.validate" |
