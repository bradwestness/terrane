//! Host bridge for Terrane's 8-pass self-hosted verification pipeline inside
//! `plates/cli/.trn/bootstrap/cli.wasm` (`cli/verify/driver::run_verify_pipeline`).
//!
//! Composes all 8 self-hosted compiler passes (`spec_parser`, `plate_linker`, `sexpr_lexer`,
//! `sexpr_parser`, `ir_checker`, `orchestrator`, `smt_vcgen` + `(host smt.solve)`, `wasm_emit`)
//! inside a single capability-confined `cli.wasm` invocation.

use crate::smt::Z3Config;
use crate::wasm::bootstrap::BOOTSTRAP_CLI_WASM;
use crate::wasm::bridge::{OutputKind, WasmArg, run_wasm_args, run_wasm_with_bytes};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::self_host_parse::lex_and_parse_raw;
use crate::wasm::tlv::{TlvReader, TlvWriter, split_status_frame};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;

/// Arithmetic proof mode used by `compiler/smt_vcgen.wasm`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmtMode {
    /// Unbounded mathematical `Int` arithmetic (default, fastest).
    #[default]
    Int = 0,
    /// Checked 64-bit signed arithmetic with overflow and 64 MiB `alloc` proof obligations.
    Checked = 1,
    /// Exact 64-bit two's-complement `(_ BitVec 64)` arithmetic matching WebAssembly `i64`.
    Bv64 = 2,
}

impl SmtMode {
    /// Numeric mode tag passed to `smt_vcgen.wasm::generate_vcs_mode`.
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        self as i64
    }

    /// Decodes a 2-bit packed mode tag (`0 = Int`, `1 = Checked`, `2 = Bv64`).
    #[must_use]
    pub const fn from_bits(bits: u64) -> Self {
        match bits & 3 {
            1 => Self::Checked,
            2 => Self::Bv64,
            _ => Self::Int,
        }
    }

    /// Canonical lowercase CLI/spec name (`"unbounded"`, `"checked"`, `"bv"`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Int => "unbounded",
            Self::Checked => "checked",
            Self::Bv64 => "bv",
        }
    }
}

impl fmt::Display for SmtMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SmtMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "unbounded" => Ok(Self::Int),
            "checked" => Ok(Self::Checked),
            "bv" => Ok(Self::Bv64),
            other => Err(format!(
                "invalid SMT proof mode '{other}'; expected 'unbounded', 'checked', or 'bv'"
            )),
        }
    }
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
    let run_cfg = RunConfig {
        fuel_limit: 400_000_000,
        ..RunConfig::default()
    };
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

/// Least-privilege capability mask matching `plates/cli/_plate.trn.v.md` (`alloc | io | fs | http | smt | wasm`).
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

    let fs_files = BTreeMap::from([
        (
            "seed/spec_parser.wasm".to_owned(),
            pipeline.spec_parser_wasm.clone(),
        ),
        (
            "seed/plate_linker.wasm".to_owned(),
            pipeline.plate_linker_wasm.clone(),
        ),
        (
            "seed/sexpr_lexer.wasm".to_owned(),
            pipeline.lexer_wasm.clone(),
        ),
        (
            "seed/sexpr_parser.wasm".to_owned(),
            pipeline.parser_wasm.clone(),
        ),
        (
            "seed/ir_checker.wasm".to_owned(),
            pipeline.checker_wasm.clone(),
        ),
        (
            "seed/orchestrator.wasm".to_owned(),
            pipeline.orchestrator_wasm.clone(),
        ),
        (
            "seed/smt_vcgen.wasm".to_owned(),
            pipeline.vcgen_wasm.clone(),
        ),
        (
            "seed/wasm_emit.wasm".to_owned(),
            pipeline.emitter_wasm.clone(),
        ),
    ]);

    let cfg = RunConfig {
        fuel_limit: 5_000_000_000,
        fs_files,
        fs_read_only: true,
        fs_max_file_bytes: 16 * 1024 * 1024,
        allowed_effects_mask: Some(CLI_VERIFY_CAP_MASK),
        smt_z3_binary: z3.binary.clone(),
        smt_use_cache: z3.use_cache,
        smt_timeout_ms: z3.timeout_ms,
        ..RunConfig::default()
    };

    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "run_verify_pipeline",
        &w.into_vec(),
        &[],
        OutputKind::Bytes,
        &cfg,
    )?;
    let raw = run.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("cli.wasm::run_verify_pipeline returned no bytes".to_owned())
    })?;
    let payload =
        split_status_frame("run_verify_pipeline", &raw, 0, 1)?.map_err(RuntimeError::Wasmtime)?;

    let mut r = TlvReader::new(payload, "run_verify_pipeline");
    let out = SelfHostVerifyOutput {
        passed: r.read_u8()? != 0,
        fail_mask: u64::from_ne_bytes(r.read_i64()?.to_ne_bytes()),
        disallowed_caps: r.read_u8()?,
        policy_violations: r.read_u32()?,
        matched_exports: r.read_u32()?,
        missing_exports: r.read_u32()?,
        arity_mismatches: r.read_u32()?,
        result_param_cheats: r.read_u32()?,
        dup_exports: r.read_u32()?,
        obligations_proved: r.read_u32()?,
        obligations_total: r.read_u32()?,
        total_compiler_fuel: u64::from_ne_bytes(r.read_i64()?.to_ne_bytes()),
        verdict_json: r.read_str()?,
        wasm_bytes: r.read_bytes()?,
    };
    Ok(out)
}
