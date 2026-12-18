//! Host bridges for Terrane's self-hosted S-expression lexer/parser, SMT-LIB2 VC generator,
//! and 8-pass verification pipeline inside `plates/cli/.trn/bootstrap/cli.wasm`.

use crate::ir::{Module, SExprError, Span, format_module};
use crate::smt::Z3Config;
use crate::wasm::bridge::{
    OutputKind, WasmArg, call_cli_framed, run_wasm_args, run_wasm_with_bytes,
};
use crate::wasm::self_host_driver::{
    PASS_CHECKER, PASS_EMITTER, PASS_LEXER, PASS_ORCHESTRATOR, PASS_PARSER, PASS_PLATE_LINKER,
    PASS_SPEC_PARSER, PASS_VCGEN, SmtMode, active_seed,
};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Token kind produced by the self-hosted Terrane S-expression lexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LexTokenKind {
    /// Opening parenthesis `'('`.
    LParen,
    /// Closing parenthesis `')'`.
    RParen,
    /// Identifier, number, keyword, or `?hole` atom.
    Atom,
}

/// Decoded token emitted by `sexpr_lexer.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexToken {
    /// Token category.
    pub kind: LexTokenKind,
    /// Slice of source text covered by this token.
    pub text: String,
    /// 0-based byte offset in source.
    pub start: usize,
    /// Byte length in source.
    pub len: usize,
    /// 1-based line and column span.
    pub span: Span,
}

/// Complete output and resource profile from running the self-hosted Wasm lexer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexRunOutput {
    /// Decoded tokens in source order.
    pub tokens: Vec<LexToken>,
    /// Exact Wasm instruction fuel consumed.
    pub fuel_consumed: u64,
    /// Linear-memory arena bytes used.
    pub arena_bytes_used: u32,
    /// Size of the self-hosted `.wasm` binary in bytes.
    pub wasm_bytes: usize,
}

/// Tokenizes `source` by executing `sexpr_lexer.wasm` inside Wasmtime.
pub fn lex_with_wasm(lexer_wasm: &[u8], source: &str) -> Result<LexRunOutput, RuntimeError> {
    let res = run_wasm_with_bytes(
        lexer_wasm,
        "tokenize",
        source.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &RunConfig::with_fuel(50_000_000),
    )?;
    let words = res
        .output_i64s
        .ok_or_else(|| RuntimeError::Wasmtime("self-hosted lexer returned no buffer".to_owned()))?;
    let count = usize::try_from(*words.first().unwrap_or(&-1))
        .map_err(|_| RuntimeError::Wasmtime("invalid lexer token count".to_owned()))?;
    let needed = count
        .checked_mul(2)
        .and_then(|v| v.checked_add(1))
        .ok_or_else(|| RuntimeError::Wasmtime("token count overflow".to_owned()))?;
    if words.len() < needed {
        return Err(RuntimeError::Wasmtime("token buffer truncated".to_owned()));
    }
    let bytes = source.as_bytes();
    let mut tokens = Vec::with_capacity(count);
    for (k, pair) in words[1..needed].as_chunks::<2>().0.iter().enumerate() {
        let (meta, span_word) = (pair[0].cast_unsigned(), pair[1].cast_unsigned());
        let kind = match meta >> 56 {
            1 => LexTokenKind::LParen,
            2 => LexTokenKind::RParen,
            3 => LexTokenKind::Atom,
            other => {
                return Err(RuntimeError::Wasmtime(format!(
                    "unknown token kind tag {other} at index {k}"
                )));
            }
        };
        let (line, col) = (
            usize::try_from((meta >> 28) & 0x0FFF_FFFF).unwrap_or(0),
            usize::try_from(meta & 0x0FFF_FFFF).unwrap_or(0),
        );
        let (start, len) = (
            usize::try_from(span_word >> 32).unwrap_or(usize::MAX),
            usize::try_from(span_word & 0xFFFF_FFFF).unwrap_or(usize::MAX),
        );
        let slice = start
            .checked_add(len)
            .and_then(|end| bytes.get(start..end))
            .ok_or_else(|| RuntimeError::Wasmtime(format!("token #{k} out of bounds")))?;
        let text = std::str::from_utf8(slice)
            .map_err(|e| RuntimeError::Wasmtime(format!("invalid UTF-8 in token #{k}: {e}")))?
            .to_owned();
        tokens.push(LexToken {
            kind,
            text,
            start,
            len,
            span: Span { line, col },
        });
    }
    Ok(LexRunOutput {
        tokens,
        fuel_consumed: res.fuel_consumed,
        arena_bytes_used: res.arena_bytes_used,
        wasm_bytes: lexer_wasm.len(),
    })
}

/// JSON-serializable summary of a two-stage self-hosted `sexpr_lexer` -> `sexpr_parser` run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseSummary {
    /// Number of top-level S-expression forms.
    pub top_level_forms: usize,
    /// Total AST nodes built in Wasm linear memory.
    pub node_count: usize,
    /// Fuel consumed by `sexpr_lexer.wasm`.
    pub lex_fuel: u64,
    /// Fuel consumed by `sexpr_parser.wasm`.
    pub parse_fuel: u64,
    /// Combined arena bytes used across lexer and parser stages.
    pub total_arena_bytes: u32,
    /// Size of `sexpr_lexer.wasm` in bytes.
    pub lexer_wasm_bytes: usize,
    /// Size of `sexpr_parser.wasm` in bytes.
    pub parser_wasm_bytes: usize,
}

pub(crate) struct RawAstOutput {
    pub(crate) ast_words: Vec<i64>,
    pub(crate) lex_fuel: u64,
    pub(crate) parse_fuel: u64,
    pub(crate) total_arena_bytes: u32,
}

pub(crate) fn lex_and_parse_raw(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    source: &str,
    run_cfg: &RunConfig,
) -> Result<RawAstOutput, RuntimeError> {
    let lex = run_wasm_with_bytes(
        lexer_wasm,
        "tokenize",
        source.as_bytes(),
        &[],
        OutputKind::I64Buf,
        run_cfg,
    )?;
    let toks = lex.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_lexer.wasm returned no token buffer".to_owned())
    })?;
    let parse = run_wasm_args(
        parser_wasm,
        "parse_tokens",
        &[WasmArg::I64Buf(&toks)],
        OutputKind::I64Buf,
        run_cfg,
    )?;
    let ast_words = parse.output_i64s.ok_or_else(|| {
        RuntimeError::Wasmtime("sexpr_parser.wasm returned no AST buffer".to_owned())
    })?;
    Ok(RawAstOutput {
        ast_words,
        lex_fuel: lex.fuel_consumed,
        parse_fuel: parse.fuel_consumed,
        total_arena_bytes: lex.arena_bytes_used.saturating_add(parse.arena_bytes_used),
    })
}

/// Runs `sexpr_lexer.wasm::tokenize` -> `sexpr_parser.wasm::parse_tokens`, returning
/// `(summary, raw_ast_words)` or a structured [`SExprError`].
pub fn parse_sexpr_summary_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    source: &str,
) -> Result<Result<(ParseSummary, Vec<i64>), SExprError>, RuntimeError> {
    let raw = lex_and_parse_raw(
        lexer_wasm,
        parser_wasm,
        source,
        &RunConfig::with_fuel(400_000_000),
    )?;
    let ast_words = raw.ast_words;
    if ast_words.len() < 4 {
        return Err(RuntimeError::Wasmtime(
            "sexpr_parser.wasm returned truncated header".to_owned(),
        ));
    }
    let u = u64::from_ne_bytes(ast_words[1].to_ne_bytes());
    let (line, col) = (
        usize::try_from((u >> 28) & 0x0FFF_FFFF).unwrap_or(1),
        usize::try_from(u & 0x0FFF_FFFF).unwrap_or(1),
    );
    match ast_words[0] {
        1 => return Ok(Err(SExprError::UnexpectedClose { line, col })),
        2 => return Ok(Err(SExprError::UnclosedList { line, col })),
        0 => {}
        other => {
            return Err(RuntimeError::Wasmtime(format!(
                "sexpr_parser.wasm unknown status {other}"
            )));
        }
    }
    let node_count = usize::try_from(ast_words[1])
        .map_err(|_| RuntimeError::Wasmtime("sexpr_parser.wasm negative node_count".to_owned()))?;
    let (mut top_level_forms, mut cur) = (0usize, ast_words[2]);
    while let Ok(idx) = usize::try_from(cur)
        && idx < node_count
        && 4 + idx * 4 + 3 < ast_words.len()
        && top_level_forms < node_count
    {
        top_level_forms += 1;
        cur = ast_words[4 + idx * 4 + 3];
    }
    Ok(Ok((
        ParseSummary {
            top_level_forms,
            node_count,
            lex_fuel: raw.lex_fuel,
            parse_fuel: raw.parse_fuel,
            total_arena_bytes: raw.total_arena_bytes,
            lexer_wasm_bytes: lexer_wasm.len(),
            parser_wasm_bytes: parser_wasm.len(),
        },
        ast_words,
    )))
}

/// Complete output and telemetry from running the self-hosted SMT-LIB2 VC generator pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostVcOutput {
    /// UTF-8 SMT-LIB2 query bundle delimited by `;@@QUERY ` header lines.
    pub smt_bundle: String,
    /// Number of `;@@QUERY ` obligations emitted.
    pub query_count: usize,
    /// Fuel consumed by `sexpr_lexer.wasm`.
    pub lex_fuel: u64,
    /// Fuel consumed by `sexpr_parser.wasm`.
    pub parse_fuel: u64,
    /// Fuel consumed by `smt_vcgen.wasm`.
    pub vcgen_fuel: u64,
    /// Combined arena bytes used across lex, parse, and vcgen stages.
    pub total_arena_bytes: u32,
    /// Size of the `smt_vcgen.wasm` binary itself.
    pub vcgen_wasm_bytes: usize,
}

/// Runs Terrane's self-hosted SMT-LIB2 VC generator pipeline in default `Int` mode.
pub fn generate_vcs_with_wasm(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    vcgen_wasm: &[u8],
    source: &str,
) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_with_wasm_mode(lexer_wasm, parser_wasm, vcgen_wasm, source, SmtMode::Int)
}

/// Runs Terrane's self-hosted SMT-LIB2 VC generator pipeline under `mode`.
pub fn generate_vcs_with_wasm_mode(
    lexer_wasm: &[u8],
    parser_wasm: &[u8],
    vcgen_wasm: &[u8],
    source: &str,
    mode: SmtMode,
) -> Result<SelfHostVcOutput, RuntimeError> {
    let run_cfg = RunConfig::with_fuel(400_000_000);
    let raw = lex_and_parse_raw(lexer_wasm, parser_wasm, source, &run_cfg)?;
    let vc_res = run_wasm_args(
        vcgen_wasm,
        "generate_vcs_mode",
        &[
            WasmArg::Bytes(source.as_bytes()),
            WasmArg::I64Buf(&raw.ast_words),
            WasmArg::Scalar(mode.as_i64()),
        ],
        OutputKind::Bytes,
        &run_cfg,
    )?;
    let smt_bundle = String::from_utf8(vc_res.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("smt_vcgen.wasm returned no SMT-LIB2 byte buffer".to_owned())
    })?)
    .map_err(|e| RuntimeError::Wasmtime(format!("smt_vcgen.wasm emitted non-UTF-8: {e}")))?;
    let query_count = smt_bundle
        .lines()
        .filter(|l| l.starts_with(";@@QUERY "))
        .count();
    Ok(SelfHostVcOutput {
        smt_bundle,
        query_count,
        lex_fuel: raw.lex_fuel,
        parse_fuel: raw.parse_fuel,
        vcgen_fuel: vc_res.fuel_consumed,
        total_arena_bytes: raw
            .total_arena_bytes
            .saturating_add(vc_res.arena_bytes_used),
        vcgen_wasm_bytes: vcgen_wasm.len(),
    })
}

const VERIFY_PROTO_V1: u8 = 1;
pub(crate) const CLI_VERIFY_CAP_MASK: u16 = 1 | 2 | 32 | 64 | 512 | 1024;

/// Bundle of all 8 self-hosted WebAssembly compiler passes for zero-Rust end-to-end verification.
#[derive(Debug, Clone)]
pub struct SelfHostPipeline {
    /// Stage 1A: `compiler/sexpr_lexer.wasm`.
    pub lexer_wasm: Vec<u8>,
    /// Stage 1B: `compiler/sexpr_parser.wasm`.
    pub parser_wasm: Vec<u8>,
    /// Stage 1C: `compiler/ir_checker.wasm`.
    pub checker_wasm: Vec<u8>,
    /// Stage 2B: `compiler/smt_vcgen.wasm`.
    pub vcgen_wasm: Vec<u8>,
    /// Stage 2A: `compiler/wasm_emit.wasm`.
    pub emitter_wasm: Vec<u8>,
    /// Stage 3A: `compiler/spec_parser.wasm`.
    pub spec_parser_wasm: Vec<u8>,
    /// Stage 3B: `compiler/plate_linker.wasm`.
    pub plate_linker_wasm: Vec<u8>,
    /// Stage 3C: `compiler/orchestrator.wasm`.
    pub orchestrator_wasm: Vec<u8>,
}

/// Complete verification & compilation report produced by the 8-pass self-hosted Wasm pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostVerifyOutput {
    /// `true` iff all 6 gates passed inside `orchestrator.wasm`.
    pub passed: bool,
    /// Bitmask of failed verification gates (`0` = all passed).
    pub fail_mask: u64,
    /// Bitmask of forbidden capabilities used by the module (`0` = clean).
    pub disallowed_caps: u8,
    /// Number of ancestor `_plate.trn.v.md` ceiling violations.
    pub policy_violations: usize,
    /// Number of spec exports matched with exact parameter arity.
    pub matched_exports: usize,
    /// Number of spec exports missing from the module.
    pub missing_exports: usize,
    /// Number of spec exports with mismatched parameter arity.
    pub arity_mismatches: usize,
    /// Number of anti-cheat `result`-named parameters detected.
    pub result_param_cheats: usize,
    /// Number of duplicate export declarations detected in the spec.
    pub dup_exports: usize,
    /// Number of Z3 proof obligations proved.
    pub obligations_proved: usize,
    /// Total Z3 proof obligations generated by `smt_vcgen.wasm`.
    pub obligations_total: usize,
    /// Validated `.wasm` bytes emitted by `wasm_emit.wasm` (empty if static check failed).
    #[serde(skip)]
    pub wasm_bytes: Vec<u8>,
    /// Compact JSON verdict string emitted directly by `orchestrator.wasm::format_verdict_json`.
    pub verdict_json: String,
    /// Combined Wasm instruction fuel consumed across all 8 self-hosted compiler passes.
    pub total_compiler_fuel: u64,
}

/// Runs the complete 8-pass self-hosted verification and compilation pipeline on
/// `(policy_srcs, spec_src, mod_src)` directly inside `cli.wasm::run_verify_pipeline`.
pub fn verify_with_self_hosted_pipeline(
    pipeline: &SelfHostPipeline,
    policy_srcs: &[&str],
    spec_src: &str,
    mod_src: &str,
    z3: &Z3Config,
) -> Result<SelfHostVerifyOutput, RuntimeError> {
    verify_with_self_hosted_pipeline_mode(pipeline, policy_srcs, spec_src, mod_src, None, z3)
}

/// Runs the 8-pass self-hosted verification pipeline inside `cli.wasm::run_verify_pipeline`
/// with an optional [`SmtMode`] override.
pub fn verify_with_self_hosted_pipeline_mode(
    pipeline: &SelfHostPipeline,
    policy_srcs: &[&str],
    spec_src: &str,
    mod_src: &str,
    smt_mode_override: Option<SmtMode>,
    z3: &Z3Config,
) -> Result<SelfHostVerifyOutput, RuntimeError> {
    let mut w = TlvWriter::with_capacity(64 + spec_src.len() + mod_src.len());
    w.push_u8(VERIFY_PROTO_V1);
    w.push_i64(smt_mode_override.map_or(-1, SmtMode::as_i64));
    w.push_u32(policy_srcs.len());
    for pol in policy_srcs {
        w.push_u32_str(pol);
    }
    w.push_u32_str(spec_src);
    w.push_u32_str(mod_src);
    let fs_files: BTreeMap<String, Vec<u8>> = [
        ("seed/spec_parser.wasm", &pipeline.spec_parser_wasm),
        ("seed/plate_linker.wasm", &pipeline.plate_linker_wasm),
        ("seed/sexpr_lexer.wasm", &pipeline.lexer_wasm),
        ("seed/sexpr_parser.wasm", &pipeline.parser_wasm),
        ("seed/ir_checker.wasm", &pipeline.checker_wasm),
        ("seed/orchestrator.wasm", &pipeline.orchestrator_wasm),
        ("seed/smt_vcgen.wasm", &pipeline.vcgen_wasm),
        ("seed/wasm_emit.wasm", &pipeline.emitter_wasm),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.clone()))
    .collect();
    let cfg = RunConfig::for_compiler_driver(fs_files, z3, 5_000_000_000, false);
    let req_bytes = w.into_vec();
    let payload = call_cli_framed("run_verify_pipeline", &[WasmArg::Bytes(&req_bytes)], &cfg)
        .map_err(RuntimeError::Wasmtime)?;
    let mut r = TlvReader::new(&payload, "run_verify_pipeline");
    Ok(SelfHostVerifyOutput {
        passed: r.read_u8()? != 0,
        fail_mask: r.read_u64()?,
        disallowed_caps: r.read_u8()?,
        policy_violations: r.read_u32()?,
        matched_exports: r.read_u32()?,
        missing_exports: r.read_u32()?,
        arity_mismatches: r.read_u32()?,
        result_param_cheats: r.read_u32()?,
        dup_exports: r.read_u32()?,
        obligations_proved: r.read_u32()?,
        obligations_total: r.read_u32()?,
        total_compiler_fuel: r.read_u64()?,
        verdict_json: r.read_str()?,
        wasm_bytes: r.read_bytes()?,
    })
}

/// Parses raw S-expressions using Terrane's embedded `sexpr_lexer.wasm` + `sexpr_parser.wasm`.
pub fn parse_sexpr_summary(source: &str) -> Result<Result<ParseSummary, SExprError>, RuntimeError> {
    Ok(
        parse_sexpr_summary_with_wasm(&active_seed(PASS_LEXER), &active_seed(PASS_PARSER), source)?
            .map(|(s, _)| s),
    )
}

/// Builds a [`SelfHostPipeline`] backed by the 8 embedded fixed-point bootstrap seeds.
#[must_use]
pub fn bootstrap_pipeline() -> SelfHostPipeline {
    SelfHostPipeline {
        lexer_wasm: active_seed(PASS_LEXER).into_owned(),
        parser_wasm: active_seed(PASS_PARSER).into_owned(),
        checker_wasm: active_seed(PASS_CHECKER).into_owned(),
        vcgen_wasm: active_seed(PASS_VCGEN).into_owned(),
        emitter_wasm: active_seed(PASS_EMITTER).into_owned(),
        spec_parser_wasm: active_seed(PASS_SPEC_PARSER).into_owned(),
        plate_linker_wasm: active_seed(PASS_PLATE_LINKER).into_owned(),
        orchestrator_wasm: active_seed(PASS_ORCHESTRATOR).into_owned(),
    }
}

/// Generates an SMT-LIB2 `;@@QUERY` bundle for `source` using embedded `smt_vcgen.wasm`.
pub fn generate_vcs_for_source(source: &str) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_for_source_mode(source, SmtMode::Int)
}

/// Generates an SMT-LIB2 `;@@QUERY` bundle for `source` under `mode`.
pub fn generate_vcs_for_source_mode(
    source: &str,
    mode: SmtMode,
) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_with_wasm_mode(
        &active_seed(PASS_LEXER),
        &active_seed(PASS_PARSER),
        &active_seed(PASS_VCGEN),
        source,
        mode,
    )
}

/// Formats `module` canonically and generates its SMT-LIB2 `;@@QUERY` bundle.
pub fn generate_vcs_for_module(module: &Module) -> Result<SelfHostVcOutput, RuntimeError> {
    generate_vcs_for_source_mode(&format_module(module), SmtMode::Int)
}
