//! Embedded bit-exact `Stage 2 == Stage 3` fixed-point WebAssembly compiler and CLI seeds.

/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/sexpr_lexer.trn`.
pub const BOOTSTRAP_LEXER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/sexpr_lexer.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/sexpr_parser.trn`.
pub const BOOTSTRAP_PARSER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/sexpr_parser.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/ir_checker.trn`.
pub const BOOTSTRAP_CHECKER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/ir_checker.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/smt_vcgen.trn`.
pub const BOOTSTRAP_VCGEN_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/smt_vcgen.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/wasm_emit.trn`.
pub const BOOTSTRAP_EMITTER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/wasm_emit.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/spec_parser.trn`.
pub const BOOTSTRAP_SPEC_PARSER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/spec_parser.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/plate_linker.trn`.
pub const BOOTSTRAP_PLATE_LINKER_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/plate_linker.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/orchestrator.trn`.
pub const BOOTSTRAP_ORCHESTRATOR_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/orchestrator.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/doc_emit.trn`.
pub const BOOTSTRAP_DOC_EMIT_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/doc_emit.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/spec_values.trn`.
pub const BOOTSTRAP_SPEC_VALUES_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/spec_values.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/spec_verify.trn`.
pub const BOOTSTRAP_SPEC_VERIFY_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/spec_verify.wasm");
/// Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/ir_opt.trn`.
pub const BOOTSTRAP_IR_OPT_WASM: &[u8] =
    include_bytes!("../../../../plates/compiler/.trn/bootstrap/ir_opt.wasm");

/// Fixed-point bootstrap `.wasm` for `plates/cli/` (`cli/main` + `cli/argv` + `cli/mcp` + `cli/workspace` + `cli/doc`).
pub const BOOTSTRAP_CLI_WASM: &[u8] =
    include_bytes!("../../../../plates/cli/.trn/bootstrap/cli.wasm");

/// All 12 embedded fixed-point bootstrap passes in canonical pipeline order.
pub const BOOTSTRAP_PASSES: [(&str, &[u8]); 12] = [
    ("sexpr_lexer", BOOTSTRAP_LEXER_WASM),
    ("sexpr_parser", BOOTSTRAP_PARSER_WASM),
    ("ir_checker", BOOTSTRAP_CHECKER_WASM),
    ("smt_vcgen", BOOTSTRAP_VCGEN_WASM),
    ("wasm_emit", BOOTSTRAP_EMITTER_WASM),
    ("spec_parser", BOOTSTRAP_SPEC_PARSER_WASM),
    ("plate_linker", BOOTSTRAP_PLATE_LINKER_WASM),
    ("orchestrator", BOOTSTRAP_ORCHESTRATOR_WASM),
    ("doc_emit", BOOTSTRAP_DOC_EMIT_WASM),
    ("spec_values", BOOTSTRAP_SPEC_VALUES_WASM),
    ("spec_verify", BOOTSTRAP_SPEC_VERIFY_WASM),
    ("ir_opt", BOOTSTRAP_IR_OPT_WASM),
];
