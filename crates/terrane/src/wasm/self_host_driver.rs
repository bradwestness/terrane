//! Host bridge for Terrane's unified self-hosted check / contract-overlay / Z3-proof / Wasm-emit
//! driver inside `plates/cli/.trn/bootstrap/cli.wasm` (`cli/verify/driver::run_compile_verify`).

use crate::ir::Span;
use crate::smt::{
    FnProofTelemetry, ObligationResult, ObligationStatus, ProofReport, ProofTelemetry, Z3Config,
};
use crate::wasm::bootstrap::BOOTSTRAP_CLI_WASM;
use crate::wasm::bridge::{OutputKind, run_wasm_with_bytes};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::seed_override::{
    PASS_CHECKER, PASS_EMITTER, PASS_IR_OPT, PASS_LEXER, PASS_PARSER, PASS_PLATE_LINKER,
    PASS_SPEC_VERIFY, PASS_VCGEN, active_seed,
};
use crate::wasm::self_host_check::{SelfHostCheckOutput, decode_check_words};
use crate::wasm::self_host_orch::CLI_VERIFY_CAP_MASK;
use crate::wasm::self_host_smt::SmtMode;
use crate::wasm::tlv::{TlvReader, TlvWriter, split_status_frame};
use std::collections::{BTreeMap, BTreeSet};

const VERIFY_PROTO_V1: u8 = 1;
const OPT_OVERLAY: u8 = 1;
const OPT_PROVE: u8 = 2;
const OPT_EMIT: u8 = 4;
const OPT_FILTER_EXPORTS: u8 = 8;

/// Request parameters for the unified self-hosted `cli.wasm::run_compile_verify` driver.
#[derive(Debug, Clone)]
pub struct CompileVerifyRequest<'a> {
    /// Logical module name attached to the decoded [`ProofReport`].
    pub module_name: &'a str,
    /// Terrane `.trn` source text (already dependency-linked if applicable).
    pub mod_src: &'a str,
    /// Whether to run `spec_verify.wasm` invariant expansion & contract overlay.
    pub do_overlay: bool,
    /// Whether to run `smt_vcgen.wasm` + `(host smt.solve)`.
    pub do_prove: bool,
    /// Whether to run `wasm_emit.wasm` (and optional export filtering).
    pub do_emit: bool,
    /// Optional module-level `## Invariants` TLV payload (for `do_overlay`).
    pub invs_tlv: Option<&'a [u8]>,
    /// Optional spec exports TLV payload (for `do_overlay`).
    pub exports_tlv: Option<&'a [u8]>,
    /// Optional allowlist of public function exports (enables `filter_wasm_exports` when `Some`).
    pub filter_exports: Option<&'a BTreeSet<String>>,
    /// SMT arithmetic proof mode passed to `smt_vcgen.wasm`.
    pub smt_mode: SmtMode,
    /// Optional modular proof function target filter (`None` proves all functions).
    pub proof_targets: Option<&'a BTreeSet<String>>,
    /// Optional Z3 solver configuration (used when `do_prove` is true).
    pub z3: Option<&'a Z3Config>,
}

impl<'a> CompileVerifyRequest<'a> {
    /// Creates a minimal check-only request with all optional stages disabled.
    #[must_use]
    pub const fn new(module_name: &'a str, mod_src: &'a str) -> Self {
        Self {
            module_name,
            mod_src,
            do_overlay: false,
            do_prove: false,
            do_emit: false,
            invs_tlv: None,
            exports_tlv: None,
            filter_exports: None,
            smt_mode: SmtMode::Int,
            proof_targets: None,
            z3: None,
        }
    }
}

/// Stage outcome returned by `cli.wasm::run_compile_verify`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompileVerifyOutcome {
    /// All requested phases completed cleanly.
    Ok,
    /// Initial `ir_checker.wasm` static check reported diagnostics.
    CheckFailed,
    /// `spec_verify.wasm` invariant expansion or contract overlay failed with export errors.
    OverlayFailed(Vec<String>),
    /// Post-overlay `ir_checker.wasm` rejected the spec-contracted source.
    ContractCheckFailed(SelfHostCheckOutput),
}

/// Structured output returned by [`run_compile_verify_self_hosted`].
#[derive(Debug, Clone)]
pub struct CompileVerifyOutput {
    /// Terminal stage outcome.
    pub outcome: CompileVerifyOutcome,
    /// Initial `ir_checker.wasm` static check summary and diagnostics.
    pub check: SelfHostCheckOutput,
    /// Expanded exports TLV when `invs_tlv` was non-empty and expanded cleanly.
    pub expanded_exports_tlv: Option<Vec<u8>>,
    /// Contract-overlaid source when it differed from `mod_src`.
    pub contracted_src: Option<String>,
    /// Z3 proof report or solver error when `do_prove` ran.
    pub smt_report: Option<Result<ProofReport, String>>,
    /// Validated (and optionally export-filtered) `.wasm` bytes when `do_emit` ran.
    pub wasm_bytes: Vec<u8>,
    /// Combined child compiler fuel consumed across all passes.
    pub total_fuel: u64,
    /// Fuel consumed by `smt_vcgen.wasm`.
    pub vcgen_fuel: u64,
    /// Fuel consumed by `wasm_emit.wasm`.
    pub emit_fuel: u64,
    /// Combined child arena bytes used across passes.
    pub total_child_arena: u32,
}

/// Executes the unified self-hosted check / overlay / prove / emit pipeline directly inside
/// `cli.wasm::run_compile_verify`.
pub fn run_compile_verify_self_hosted(
    req: &CompileVerifyRequest<'_>,
) -> Result<CompileVerifyOutput, RuntimeError> {
    let mut mode_flags = 0u8;
    if req.do_overlay {
        mode_flags |= OPT_OVERLAY;
    }
    if req.do_prove {
        mode_flags |= OPT_PROVE;
    }
    if req.do_emit {
        mode_flags |= OPT_EMIT;
    }
    if req.filter_exports.is_some() {
        mode_flags |= OPT_FILTER_EXPORTS;
    }

    let target_section = encode_target_section(req.proof_targets);
    let allow_uleb = encode_allow_exports_uleb(req.filter_exports)?;

    let mut w = TlvWriter::with_capacity(64 + req.mod_src.len());
    w.push_u8(VERIFY_PROTO_V1);
    w.push_u8(mode_flags);
    w.push_i64(req.smt_mode.as_i64());
    w.push_u32_str(req.mod_src);
    w.push_u32_bytes(req.invs_tlv.unwrap_or(&[]));
    w.push_u32_bytes(req.exports_tlv.unwrap_or(&[]));
    w.push_u32_bytes(&target_section);
    w.push_u32_bytes(&allow_uleb);

    let (fs_files, checker_len) = mount_compile_verify_seeds(req);
    let default_z3 = Z3Config::default();
    let z3 = req.z3.unwrap_or(&default_z3);

    let cfg = RunConfig {
        fuel_limit: 5_000_000_000,
        wasm_exec_max_fuel: 4_000_000_000,
        fs_files,
        fs_read_only: true,
        fs_max_file_bytes: 16 * 1024 * 1024,
        allowed_effects_mask: Some(CLI_VERIFY_CAP_MASK),
        smt_z3_binary: z3.binary.clone(),
        smt_use_cache: z3.use_cache,
        smt_timeout_ms: z3.timeout_ms,
        smt_offline: !req.do_prove,
        ..RunConfig::default()
    };

    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "run_compile_verify",
        &w.into_vec(),
        &[],
        OutputKind::Bytes,
        &cfg,
    )?;
    let raw = run.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("cli.wasm::run_compile_verify returned no bytes".to_owned())
    })?;
    let payload =
        split_status_frame("run_compile_verify", &raw, 0, 1)?.map_err(RuntimeError::Wasmtime)?;

    decode_compile_verify_output(payload, req, checker_len)
}

fn mount_compile_verify_seeds(
    req: &CompileVerifyRequest<'_>,
) -> (BTreeMap<String, Vec<u8>>, usize) {
    let checker = active_seed(PASS_CHECKER).into_owned();
    let checker_len = checker.len();
    let mut fs_files = BTreeMap::new();
    fs_files.insert(
        "seed/sexpr_lexer.wasm".to_owned(),
        active_seed(PASS_LEXER).into_owned(),
    );
    fs_files.insert(
        "seed/sexpr_parser.wasm".to_owned(),
        active_seed(PASS_PARSER).into_owned(),
    );
    fs_files.insert("seed/ir_checker.wasm".to_owned(), checker);
    if req.do_overlay {
        fs_files.insert(
            "seed/spec_verify.wasm".to_owned(),
            active_seed(PASS_SPEC_VERIFY).into_owned(),
        );
    }
    if req.do_prove {
        fs_files.insert(
            "seed/smt_vcgen.wasm".to_owned(),
            active_seed(PASS_VCGEN).into_owned(),
        );
    }
    if req.do_emit {
        fs_files.insert(
            "seed/ir_opt.wasm".to_owned(),
            active_seed(PASS_IR_OPT).into_owned(),
        );
        fs_files.insert(
            "seed/wasm_emit.wasm".to_owned(),
            active_seed(PASS_EMITTER).into_owned(),
        );
        if req.filter_exports.is_some() {
            fs_files.insert(
                "seed/plate_linker.wasm".to_owned(),
                active_seed(PASS_PLATE_LINKER).into_owned(),
            );
        }
    }
    (fs_files, checker_len)
}

fn decode_compile_verify_output(
    payload: &[u8],
    req: &CompileVerifyRequest<'_>,
    checker_len: usize,
) -> Result<CompileVerifyOutput, RuntimeError> {
    let mut r = TlvReader::new(payload, "run_compile_verify");
    let outcome_tag = r.read_u8()?;
    let total_fuel = u64::from_ne_bytes(r.read_i64()?.to_ne_bytes());
    let lex_fuel = u64::from_ne_bytes(r.read_i64()?.to_ne_bytes());
    let parse_fuel = u64::from_ne_bytes(r.read_i64()?.to_ne_bytes());
    let check_fuel = u64::from_ne_bytes(r.read_i64()?.to_ne_bytes());
    let vcgen_fuel = u64::from_ne_bytes(r.read_i64()?.to_ne_bytes());
    let emit_fuel = u64::from_ne_bytes(r.read_i64()?.to_ne_bytes());
    let total_child_arena = u32::try_from(r.read_u32()?).unwrap_or(u32::MAX);

    let chk_raw = r.read_bytes()?;
    let overlay_err_raw = r.read_bytes()?;
    let c_chk_raw = r.read_bytes()?;
    let expanded_raw = r.read_bytes()?;
    let contracted_raw = r.read_bytes()?;
    let smt_raw = r.read_bytes()?;
    let wasm_bytes = r.read_bytes()?;

    let chk_words = decode_le_i64s(&chk_raw);
    let check = decode_check_words(
        req.mod_src,
        &chk_words,
        (lex_fuel, parse_fuel, check_fuel),
        total_child_arena,
        checker_len,
    )?;

    let contracted_src = if contracted_raw.is_empty() {
        None
    } else {
        Some(String::from_utf8(contracted_raw).map_err(|e| {
            RuntimeError::Wasmtime(format!("run_compile_verify bad contracted UTF-8: {e}"))
        })?)
    };
    let expanded_exports_tlv = (!expanded_raw.is_empty()).then_some(expanded_raw);

    let outcome = match outcome_tag {
        0 => CompileVerifyOutcome::Ok,
        1 => CompileVerifyOutcome::CheckFailed,
        2 => CompileVerifyOutcome::OverlayFailed(decode_overlay_errors(&overlay_err_raw)),
        3 => {
            let src_for_diag = contracted_src.as_deref().unwrap_or(req.mod_src);
            let c_words = decode_le_i64s(&c_chk_raw);
            let c_check = decode_check_words(src_for_diag, &c_words, (0, 0, 0), 0, checker_len)?;
            CompileVerifyOutcome::ContractCheckFailed(c_check)
        }
        other => {
            return Err(RuntimeError::Wasmtime(format!(
                "run_compile_verify unknown outcome {other}"
            )));
        }
    };

    let smt_report = if smt_raw.is_empty() {
        None
    } else {
        Some(decode_smt_solve_resp(req.module_name, &smt_raw)?)
    };

    Ok(CompileVerifyOutput {
        outcome,
        check,
        expanded_exports_tlv,
        contracted_src,
        smt_report,
        wasm_bytes,
        total_fuel,
        vcgen_fuel,
        emit_fuel,
        total_child_arena,
    })
}

fn encode_target_section(targets: Option<&BTreeSet<String>>) -> Vec<u8> {
    let Some(set) = targets else {
        return 0u32.to_le_bytes().to_vec();
    };
    let mut w = TlvWriter::with_capacity(4 + set.len() * 16);
    w.push_u32(set.len());
    for name in set {
        w.push_u32_str(name);
    }
    w.into_vec()
}

fn encode_allow_exports_uleb(allowed: Option<&BTreeSet<String>>) -> Result<Vec<u8>, RuntimeError> {
    let Some(names) = allowed else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for name in names {
        let mut nlen = u32::try_from(name.len())
            .map_err(|_| RuntimeError::Wasmtime("export name exceeds u32 length".to_owned()))?;
        loop {
            let mut b = (nlen & 0x7F) as u8;
            nlen >>= 7;
            if nlen != 0 {
                b |= 0x80;
            }
            out.push(b);
            if nlen == 0 {
                break;
            }
        }
        out.extend_from_slice(name.as_bytes());
    }
    Ok(out)
}

fn decode_le_i64s(raw: &[u8]) -> Vec<i64> {
    raw.as_chunks::<8>()
        .0
        .iter()
        .copied()
        .map(i64::from_le_bytes)
        .collect()
}

fn decode_overlay_errors(rest: &[u8]) -> Vec<String> {
    let mut r = TlvReader::new(rest, "overlay_spec_contracts");
    if let Ok(msgs) = r.read_str_list()
        && r.expect_eof().is_ok()
        && !msgs.is_empty()
    {
        return msgs;
    }
    vec![String::from_utf8_lossy(rest).into_owned()]
}

fn decode_smt_solve_resp(
    module_name: &str,
    raw: &[u8],
) -> Result<Result<ProofReport, String>, RuntimeError> {
    let mut r = TlvReader::new(raw, "smt.solve");
    let status = r.read_u8()?;
    if status != 0 {
        let msg = r.read_str()?;
        return Ok(Err(msg));
    }
    let proved = r.read_u32()?;
    let total = r.read_u32()?;
    let failed = r.read_u32()?;
    let ob_count = r.read_u32()?;
    let mut obligations = Vec::with_capacity(ob_count);
    for _ in 0..ob_count {
        let ob_status = match r.read_u8()? {
            0 => ObligationStatus::Proved,
            1 => ObligationStatus::Counterexample,
            _ => ObligationStatus::Unknown,
        };
        let line = r.read_u32()?;
        let col = r.read_u32()?;
        let function = r.read_str()?;
        let kind = r.read_str()?;
        let description = r.read_str()?;
        let ce_cnt = r.read_u32()?;
        let counterexample = if ce_cnt == 0 {
            None
        } else {
            let mut map = BTreeMap::new();
            for _ in 0..ce_cnt {
                let k = r.read_str()?;
                let v = r.read_str()?;
                map.insert(k, v);
            }
            Some(map)
        };
        obligations.push(ObligationResult {
            function,
            kind,
            description,
            span: Span { line, col },
            status: ob_status,
            counterexample,
        });
    }
    let telemetry = if !r.rest().is_empty() && r.read_u8()? != 0 {
        let (pool_used, pool_cap, pool_pct, total_ms) =
            (r.read_u64()?, r.read_u64()?, r.read_u8()?, r.read_u64()?);
        let fn_cnt = r.read_u32()?;
        let mut per_fn = Vec::with_capacity(fn_cnt.min(4096));
        for _ in 0..fn_cnt {
            per_fn.push(FnProofTelemetry {
                function: r.read_str()?,
                obligations: r.read_u32()?,
                proved: r.read_u32()?,
                elapsed_ms: r.read_u64()?,
                max_obligation_ms: r.read_u64()?,
            });
        }
        Some(ProofTelemetry {
            pool_used,
            pool_cap,
            pool_pct,
            total_ms,
            per_fn,
        })
    } else {
        None
    };
    Ok(Ok(ProofReport {
        module: module_name.to_owned(),
        all_proved: failed == 0,
        total,
        proved,
        failed,
        obligations,
        telemetry,
    }))
}
