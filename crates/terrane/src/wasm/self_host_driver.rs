//! Host bridge for Terrane's unified self-hosted check / contract-overlay / Z3-proof / Wasm-emit
//! driver inside `plates/cli/.trn/bootstrap/cli.wasm` (`cli/verify/driver::run_compile_verify`).

use crate::ir::{Module, format_module};
use crate::smt::{ProofReport, Z3Config};
use crate::wasm::bridge::{OutputKind, decode_le_i64s, run_wasm_with_bytes};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::self_host_check::{SelfHostCheckOutput, decode_check_words};
use crate::wasm::tlv::{TlvReader, TlvWriter, rt_err, split_status_frame};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;
use thiserror::Error;

const VERIFY_PROTO_V1: u8 = 1;

macro_rules! bootstrap_seeds {
    ($(($const_name:ident, $name:literal)),+ $(,)?) => {
        $(
            #[doc = concat!("Fixed-point bootstrap `.wasm` for `plates/compiler/.trn/", $name, ".trn`.")]
            pub const $const_name: &[u8] =
                include_bytes!(concat!("../../../../plates/compiler/.trn/bootstrap/", $name, ".wasm"));
        )+
        /// All 12 embedded fixed-point bootstrap passes in canonical pipeline order.
        pub const BOOTSTRAP_PASSES: [(&str, &[u8]); 12] = [$(($name, $const_name)),+];
    };
}

bootstrap_seeds![
    (BOOTSTRAP_LEXER_WASM, "sexpr_lexer"),
    (BOOTSTRAP_PARSER_WASM, "sexpr_parser"),
    (BOOTSTRAP_CHECKER_WASM, "ir_checker"),
    (BOOTSTRAP_VCGEN_WASM, "smt_vcgen"),
    (BOOTSTRAP_EMITTER_WASM, "wasm_emit"),
    (BOOTSTRAP_SPEC_PARSER_WASM, "spec_parser"),
    (BOOTSTRAP_PLATE_LINKER_WASM, "plate_linker"),
    (BOOTSTRAP_ORCHESTRATOR_WASM, "orchestrator"),
    (BOOTSTRAP_DOC_EMIT_WASM, "doc_emit"),
    (BOOTSTRAP_SPEC_VALUES_WASM, "spec_values"),
    (BOOTSTRAP_SPEC_VERIFY_WASM, "spec_verify"),
    (BOOTSTRAP_IR_OPT_WASM, "ir_opt"),
];

/// Fixed-point bootstrap `.wasm` for `plates/cli/`.
pub const BOOTSTRAP_CLI_WASM: &[u8] =
    include_bytes!("../../../../plates/cli/.trn/bootstrap/cli.wasm");

pub(crate) const PASS_LEXER: usize = 0;
pub(crate) const PASS_PARSER: usize = 1;
pub(crate) const PASS_CHECKER: usize = 2;
pub(crate) const PASS_VCGEN: usize = 3;
pub(crate) const PASS_EMITTER: usize = 4;
pub(crate) const PASS_SPEC_PARSER: usize = 5;
pub(crate) const PASS_PLATE_LINKER: usize = 6;
pub(crate) const PASS_ORCHESTRATOR: usize = 7;
pub(crate) const PASS_SPEC_VERIFY: usize = 10;
pub(crate) const PASS_IR_OPT: usize = 11;

thread_local! {
    static ACTIVE_OVERRIDE: RefCell<Option<Vec<Vec<u8>>>> = const { RefCell::new(None) };
}
#[must_use]
pub(crate) fn active_seed(pass_idx: usize) -> Cow<'static, [u8]> {
    ACTIVE_OVERRIDE.with(|cell| {
        if let Some(ref seeds) = *cell.borrow()
            && let Some(bytes) = seeds.get(pass_idx)
        {
            return Cow::Owned(bytes.clone());
        }
        Cow::Borrowed(BOOTSTRAP_PASSES[pass_idx].1)
    })
}
struct OverrideGuard(Option<Vec<Vec<u8>>>);
impl Drop for OverrideGuard {
    fn drop(&mut self) {
        ACTIVE_OVERRIDE.with(|cell| *cell.borrow_mut() = self.0.take());
    }
}
/// Executes `f` with all `*_self_hosted` compiler calls on the current thread routed to `seeds`
/// (in [`BOOTSTRAP_PASSES`] order) instead of the compiled-in embedded `.wasm` bytes.
pub fn with_bootstrap_override<T>(seeds: &[Vec<u8>], f: impl FnOnce() -> T) -> T {
    let prev = ACTIVE_OVERRIDE.with(|cell| cell.borrow_mut().replace(seeds.to_vec()));
    let _guard = OverrideGuard(prev);
    f()
}
/// Errors encountered during self-hosted WebAssembly emission or export filtering.
#[derive(Debug, Error)]
pub enum EmitError {
    /// Self-hosted compiler pipeline failed at runtime.
    #[error("self-hosted Wasm emission failed: {0}")]
    Runtime(#[from] RuntimeError),
    /// Emitted or export-filtered WebAssembly failed `wasmparser` validation.
    #[error("emitted WebAssembly failed validation: {0}")]
    ValidationFailed(String),
}
/// Compiles `module` into an optimized, validated `.wasm` binary exporting every function.
pub fn emit_wasm(module: &Module) -> Result<Vec<u8>, EmitError> {
    emit_wasm_with_exports(module, None)
}
/// Compiles `module` into an optimized, validated `.wasm` binary with optional export filtering.
pub fn emit_wasm_with_exports(
    module: &Module,
    public_exports: Option<&BTreeSet<String>>,
) -> Result<Vec<u8>, EmitError> {
    let source = format_module(module);
    let req = CompileVerifyRequest {
        do_emit: true,
        filter_exports: public_exports,
        ..CompileVerifyRequest::new(&module.name, &source)
    };
    let out = run_compile_verify_self_hosted(&req)?;
    if out.outcome == CompileVerifyOutcome::CheckFailed {
        let msgs: Vec<String> = out
            .check
            .diagnostics
            .iter()
            .map(|d| d.format_with_prefix(None, false))
            .collect();
        return Err(EmitError::ValidationFailed(msgs.join("; ")));
    }
    Ok(out.wasm_bytes)
}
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
    /// Optional hydrated `## Constants` TLV payload (for `do_overlay` constant consistency checks).
    pub consts_tlv: Option<&'a [u8]>,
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
            consts_tlv: None,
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
    let mode_flags = u8::from(req.do_overlay)
        | (u8::from(req.do_prove) << 1)
        | (u8::from(req.do_emit) << 2)
        | (u8::from(req.filter_exports.is_some()) << 3);
    let mut w = TlvWriter::with_capacity(64 + req.mod_src.len());
    w.push_u8(VERIFY_PROTO_V1);
    w.push_u8(mode_flags);
    w.push_i64(req.smt_mode.as_i64());
    w.push_u32_str(req.mod_src);
    w.push_u32_bytes(req.invs_tlv.unwrap_or(&[]));
    w.push_u32_bytes(req.exports_tlv.unwrap_or(&[]));
    let mut tw = TlvWriter::with_capacity(4 + req.proof_targets.map_or(0, |s| s.len() * 16));
    tw.push_u32(req.proof_targets.map_or(0, BTreeSet::len));
    for name in req.proof_targets.into_iter().flatten() {
        tw.push_u32_str(name);
    }
    w.push_u32_bytes(&tw.into_vec());
    w.push_u32_bytes(&encode_allow_exports_uleb(req.filter_exports)?);
    if let Some(consts) = req.consts_tlv.filter(|c| !c.is_empty()) {
        w.push_u32_bytes(consts);
    }

    let (fs_files, checker_len) = mount_compile_verify_seeds(req);
    let default_z3 = Z3Config::default();
    let z3 = req.z3.unwrap_or(&default_z3);
    let cfg = RunConfig::for_compiler_driver(fs_files, z3, 5_000_000_000, !req.do_prove);
    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "run_compile_verify",
        &w.into_vec(),
        &[],
        OutputKind::Bytes,
        &cfg,
    )?;
    let last_smt = run.last_smt_report;
    let raw = run.output_bytes.ok_or_else(|| {
        RuntimeError::Wasmtime("cli.wasm::run_compile_verify returned no bytes".to_owned())
    })?;
    let payload =
        split_status_frame("run_compile_verify", &raw, 0, 1)?.map_err(RuntimeError::Wasmtime)?;
    decode_compile_verify_output(payload, req, checker_len, last_smt)
}
fn mount_compile_verify_seeds(
    req: &CompileVerifyRequest<'_>,
) -> (BTreeMap<String, Vec<u8>>, usize) {
    let mut fs_files = BTreeMap::new();
    for (enabled, key, pass) in [
        (true, "seed/sexpr_lexer.wasm", PASS_LEXER),
        (true, "seed/sexpr_parser.wasm", PASS_PARSER),
        (true, "seed/ir_checker.wasm", PASS_CHECKER),
        (req.do_overlay, "seed/spec_verify.wasm", PASS_SPEC_VERIFY),
        (req.do_prove, "seed/smt_vcgen.wasm", PASS_VCGEN),
        (req.do_emit, "seed/ir_opt.wasm", PASS_IR_OPT),
        (req.do_emit, "seed/wasm_emit.wasm", PASS_EMITTER),
        (
            req.do_emit && req.filter_exports.is_some(),
            "seed/plate_linker.wasm",
            PASS_PLATE_LINKER,
        ),
    ] {
        if enabled {
            fs_files.insert(key.to_owned(), active_seed(pass).into_owned());
        }
    }
    let checker_len = fs_files.get("seed/ir_checker.wasm").map_or(0, Vec::len);
    (fs_files, checker_len)
}
fn decode_compile_verify_output(
    payload: &[u8],
    req: &CompileVerifyRequest<'_>,
    checker_len: usize,
    last_smt: Option<Result<ProofReport, String>>,
) -> Result<CompileVerifyOutput, RuntimeError> {
    let mut r = TlvReader::new(payload, "run_compile_verify");
    let outcome_tag = r.read_u8()?;
    let mut f6 = [0u64; 6];
    for s in &mut f6 {
        *s = r.read_u64()?;
    }
    let [
        total_fuel,
        lex_fuel,
        parse_fuel,
        check_fuel,
        vcgen_fuel,
        emit_fuel,
    ] = f6;
    let total_child_arena = u32::try_from(r.read_u32()?).unwrap_or(u32::MAX);
    let mut b7 = Vec::with_capacity(7);
    for _ in 0..7 {
        b7.push(r.read_bytes()?);
    }
    let [
        chk_raw,
        overlay_err_raw,
        c_chk_raw,
        expanded_raw,
        contracted_raw,
        smt_raw,
        wasm_bytes,
    ]: [Vec<u8>; 7] = b7.try_into().expect("7 byte fields");
    let check = decode_check_words(
        req.mod_src,
        &decode_le_i64s(&chk_raw),
        (lex_fuel, parse_fuel, check_fuel),
        total_child_arena,
        checker_len,
    )?;
    let contracted_src = (!contracted_raw.is_empty())
        .then(|| {
            String::from_utf8(contracted_raw)
                .map_err(|e| rt_err(format!("run_compile_verify bad contracted UTF-8: {e}")))
        })
        .transpose()?;
    let outcome = match outcome_tag {
        0 => CompileVerifyOutcome::Ok,
        1 => CompileVerifyOutcome::CheckFailed,
        2 => CompileVerifyOutcome::OverlayFailed(decode_overlay_errors(&overlay_err_raw)),
        3 => {
            let src = contracted_src.as_deref().unwrap_or(req.mod_src);
            CompileVerifyOutcome::ContractCheckFailed(decode_check_words(
                src,
                &decode_le_i64s(&c_chk_raw),
                (0, 0, 0),
                0,
                checker_len,
            )?)
        }
        other => {
            return Err(rt_err(format!(
                "run_compile_verify unknown outcome {other}"
            )));
        }
    };
    let smt_report = (!smt_raw.is_empty())
        .then(|| -> Result<_, RuntimeError> {
            Ok(if let Some(res) = last_smt {
                res.map(|mut r| {
                    req.module_name.clone_into(&mut r.module);
                    r
                })
            } else {
                let mut sr = TlvReader::new(&smt_raw, "smt.solve");
                Err(if sr.read_u8()? != 0 {
                    sr.read_str()?
                } else {
                    "missing host smt.solve report".to_owned()
                })
            })
        })
        .transpose()?;
    Ok(CompileVerifyOutput {
        outcome,
        check,
        expanded_exports_tlv: (!expanded_raw.is_empty()).then_some(expanded_raw),
        contracted_src,
        smt_report,
        wasm_bytes,
        total_fuel,
        vcgen_fuel,
        emit_fuel,
        total_child_arena,
    })
}
fn encode_allow_exports_uleb(allowed: Option<&BTreeSet<String>>) -> Result<Vec<u8>, RuntimeError> {
    let mut out = Vec::new();
    for name in allowed.into_iter().flatten() {
        let mut n = u32::try_from(name.len()).map_err(|_| rt_err("export name exceeds u32"))?;
        while n >= 0x80 {
            out.push(u8::try_from(n & 0x7F).unwrap_or(0) | 0x80);
            n >>= 7;
        }
        out.push(u8::try_from(n & 0x7F).unwrap_or(0));
        out.extend_from_slice(name.as_bytes());
    }
    Ok(out)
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
