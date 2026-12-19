//! Capability-confined nested Wasmtime execution host runtime (`wasm.exec`, protocol v1 raw & v2 typed).

use crate::ir::Module as IrModule;
use crate::smt::{ObligationStatus, ProofReport, Z3Config, prove_smt_bundle_subset};
use crate::wasm::bridge::{
    OutputKind, WasmArg, alloc_guest_bytes, encode_i64_slice, read_guest_bytes, run_wasm_args,
};
use crate::wasm::runtime::{VirtualHost, wrap_env};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::typed_bridge::run_wasm_typed_outcome;
use crate::wasm::typed_val::{decode_typed_val_reader, write_typed_val};
use crate::wasm::{RunConfig, RuntimeError, SimHttpResponse};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use wasmtime::{Caller, Linker};

const WASM_EXEC_PROTO_V1: u8 = 1;
const WASM_EXEC_PROTO_V2: u8 = 2;
const MAX_NESTING_DEPTH: u8 = 4;
const MAX_ARGS: usize = 16;
const MAX_TYPED_ARGS: usize = 32;
const MAX_VHOST_ENTRIES: usize = 256;
pub(crate) const DEFAULT_CHILD_FUEL: u64 = 1_000_000_000;
const CAP_META_MASK: u16 = 512 | 1024;
const ALL_CAP_BITS: u16 = 2047;
const FLAG_VALIDATE_WASM_OUTPUT: u8 = 1;
const VHOST_FLAG_SEED: u8 = 1;
const VHOST_FLAG_CLOCK: u8 = 2;
const VHOST_FLAG_CLOCK_START: u8 = 4;

#[derive(Debug, Clone)]
pub(crate) struct WasmExecHostState {
    pub(crate) nesting_depth: u8,
    pub(crate) max_child_fuel: u64,
    pub(crate) parent_allowed_mask: Option<u16>,
    pub(crate) offline: bool,
    pub(crate) typed_module: Option<Arc<IrModule>>,
    pub(crate) calls: u64,
}
impl WasmExecHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        Self {
            nesting_depth: cfg.wasm_exec_depth,
            max_child_fuel: cfg.wasm_exec_max_fuel,
            parent_allowed_mask: cfg.allowed_effects_mask,
            offline: cfg.wasm_exec_offline,
            typed_module: cfg.wasm_exec_typed_module.clone(),
            calls: 0,
        }
    }
}
enum DecodedArg {
    Scalar(i64),
    Bytes(Vec<u8>),
    I64Buf(Vec<i64>),
}

use crate::wasm::tlv::encode_err_frame as encode_exec_error;

fn child_run_cfg(
    req_fuel: u64,
    default_fuel: u64,
    max_fuel: u64,
    depth: u8,
    parent_mask: Option<u16>,
    requested_mask: i64,
) -> RunConfig {
    let parent_bits = parent_mask.unwrap_or(ALL_CAP_BITS);
    let mask = if requested_mask < 0 {
        parent_bits & !CAP_META_MASK
    } else {
        parent_bits & (u16::try_from(requested_mask).unwrap_or(0) & ALL_CAP_BITS)
    };
    RunConfig {
        fuel_limit: (if req_fuel == 0 {
            default_fuel
        } else {
            req_fuel
        })
        .min(max_fuel),
        allowed_effects_mask: Some(mask),
        wasm_exec_depth: depth.saturating_add(1),
        wasm_exec_max_fuel: max_fuel,
        ..RunConfig::default()
    }
}
fn run_v1_exec(
    wasm_bytes: &[u8],
    req_bytes: &[u8],
    depth: u8,
    max_fuel: u64,
    parent_mask: Option<u16>,
) -> Result<Vec<u8>, RuntimeError> {
    let mut r = TlvReader::new(req_bytes, "wasm.exec");
    let err = |m: String| RuntimeError::Wasmtime(m);
    let version = r.read_u8()?;
    if version != WASM_EXEC_PROTO_V1 {
        return Err(err(format!(
            "unsupported wasm.exec protocol version {version}"
        )));
    }
    let fn_name = r.read_str()?;
    let out_kind = match r.read_u8()? {
        0 => OutputKind::Scalar,
        1 => OutputKind::Bytes,
        2 => OutputKind::I64Buf,
        other => return Err(err(format!("invalid wasm.exec output kind {other}"))),
    };
    let (flags, req_fuel, requested_mask) = (
        r.read_u8()?,
        u64::try_from(r.read_i64()?).unwrap_or(0),
        r.read_i64()?,
    );
    let decoded = r.read_list(MAX_ARGS, |r| match r.read_u8()? {
        0 => Ok(DecodedArg::Scalar(r.read_i64()?)),
        1 => Ok(DecodedArg::Bytes(r.read_bytes()?)),
        2 => {
            let blen = r
                .read_u32()?
                .checked_mul(8)
                .ok_or_else(|| err("i64 buf length overflow".to_owned()))?;
            Ok(DecodedArg::I64Buf(crate::wasm::bridge::decode_le_i64s(
                r.take(blen)?,
            )))
        }
        other => Err(err(format!("unknown wasm.exec arg kind {other}"))),
    })?;
    let wasm_args: Vec<WasmArg<'_>> = decoded
        .iter()
        .map(|a| match a {
            DecodedArg::Scalar(v) => WasmArg::Scalar(*v),
            DecodedArg::Bytes(b) => WasmArg::Bytes(b),
            DecodedArg::I64Buf(w) => WasmArg::I64Buf(w),
        })
        .collect();
    let child_cfg = child_run_cfg(
        req_fuel,
        max_fuel,
        max_fuel,
        depth,
        parent_mask,
        requested_mask,
    );
    let run = run_wasm_args(wasm_bytes, &fn_name, &wasm_args, out_kind, &child_cfg)?;
    let payload = match out_kind {
        OutputKind::Bytes => {
            let bytes = run.output_bytes.unwrap_or_default();
            if (flags & FLAG_VALIDATE_WASM_OUTPUT) != 0 && !bytes.is_empty() {
                wasmparser::Validator::new()
                    .validate_all(&bytes)
                    .map_err(|e| err(format!("invalid emitted wasm: {e}")))?;
            }
            bytes
        }
        OutputKind::I64Buf => encode_i64_slice(&run.output_i64s.unwrap_or_default()),
        OutputKind::Scalar => Vec::new(),
    };
    let mut w = TlvWriter::with_capacity(25 + payload.len());
    w.push_u8(0);
    w.push_u64(run.fuel_consumed);
    w.push_u32(usize::try_from(run.arena_bytes_used).unwrap_or(usize::MAX));
    w.push_i64(run.return_i64);
    w.push_u32_bytes(&payload);
    Ok(w.into_vec())
}
fn run_v2_exec(
    wasm_bytes: &[u8],
    req_bytes: &[u8],
    module_ir: &IrModule,
    depth: u8,
    max_fuel: u64,
    parent_mask: Option<u16>,
) -> Result<Vec<u8>, RuntimeError> {
    let mut r = TlvReader::new(req_bytes, "wasm.exec.v2");
    let _ = r.read_u8()?;
    let (fn_name, req_fuel, requested_mask, vhost_flags, seed, start_clock) = (
        r.read_str()?,
        u64::try_from(r.read_i64()?).unwrap_or(0),
        r.read_i64()?,
        r.read_u8()?,
        r.read_u64()?,
        r.read_i64()?,
    );
    let db_entries = r.read_bytes_map(MAX_VHOST_ENTRIES)?;
    let fs_files = r.read_bytes_map(MAX_VHOST_ENTRIES)?;
    let http_routes: BTreeMap<_, _> = r
        .read_list(MAX_VHOST_ENTRIES, |r| {
            let (key, status) = (r.read_str()?, u16::try_from(r.read_u16()?).unwrap_or(200));
            Ok((key, SimHttpResponse::with_status(status, r.read_bytes()?)))
        })?
        .into_iter()
        .collect();
    let args = r.read_list(MAX_TYPED_ARGS, |r| decode_typed_val_reader(r, false))?;
    let mut child_cfg = child_run_cfg(
        req_fuel,
        DEFAULT_CHILD_FUEL,
        max_fuel,
        depth,
        parent_mask,
        requested_mask,
    );
    child_cfg.db_entries = db_entries;
    child_cfg.fs_files = fs_files;
    child_cfg.http_routes = http_routes;
    if (vhost_flags & VHOST_FLAG_SEED) != 0 {
        child_cfg.seed = seed;
    }
    if (vhost_flags & VHOST_FLAG_CLOCK) != 0 {
        child_cfg.start_clock = start_clock;
        child_cfg.clock_step = 0;
    } else if (vhost_flags & VHOST_FLAG_CLOCK_START) != 0 {
        child_cfg.start_clock = start_clock;
    }
    let (fault, res) = run_wasm_typed_outcome(wasm_bytes, module_ir, &fn_name, &args, &child_cfg)?;
    let ret_tlv = if let Some(name) = fault {
        name.as_bytes().to_vec()
    } else {
        let mut rw = TlvWriter::with_capacity(32);
        write_typed_val(&mut rw, &res.return_val);
        rw.into_vec()
    };
    let mut w = TlvWriter::with_capacity(64 + ret_tlv.len() + res.stdout.len());
    w.push_u8(if fault.is_some() { 2 } else { 0 });
    w.push_u64(res.fuel_consumed);
    w.push_u32(usize::try_from(res.arena_bytes_used).unwrap_or(usize::MAX));
    w.push_i64(res.final_clock);
    w.push_u32_bytes(&ret_tlv);
    w.push_u32_str(&res.stdout);
    w.push_bytes_map(&res.db_entries);
    w.push_bytes_map(&res.fs_files);
    w.push_u32(res.http_log.len());
    for req in &res.http_log {
        w.push_u32_str(&req.method);
        w.push_u32_str(&req.url);
        w.push_u32_bytes(&req.body);
    }
    Ok(w.into_vec())
}
fn handle_wasm_exec(
    caller: &mut Caller<'_, VirtualHost>,
    wasm_handle: i64,
    req_handle: i64,
) -> wasmtime::Result<i64> {
    let wasm_bytes = read_guest_bytes(caller, wasm_handle, "wasm.exec")?;
    let req_bytes = read_guest_bytes(caller, req_handle, "wasm.exec")?;
    let (depth, max_fuel, parent_mask, offline, typed_module) = {
        let s = &mut caller.data_mut().wasm_exec_state;
        s.calls += 1;
        (
            s.nesting_depth,
            s.max_child_fuel,
            s.parent_allowed_mask,
            s.offline,
            s.typed_module.clone(),
        )
    };
    let resp = if offline {
        encode_exec_error("wasm.exec disabled in offline mode")
    } else if depth >= MAX_NESTING_DEPTH {
        encode_exec_error("wasm.exec nesting depth limit exceeded")
    } else if req_bytes.first().copied() == Some(WASM_EXEC_PROTO_V2) {
        match typed_module.as_deref() {
            Some(ir) => run_v2_exec(&wasm_bytes, &req_bytes, ir, depth, max_fuel, parent_mask)
                .unwrap_or_else(|err| encode_exec_error(&err.to_string())),
            None => encode_exec_error("wasm.exec v2 requires wasm_exec_typed_module on RunConfig"),
        }
    } else {
        run_v1_exec(&wasm_bytes, &req_bytes, depth, max_fuel, parent_mask)
            .unwrap_or_else(|err| encode_exec_error(&err.to_string()))
    };
    alloc_guest_bytes(caller, &resp, "wasm.exec")
}

pub(crate) fn register_wasm_exec_host_fns(
    linker: &mut Linker<VirtualHost>,
) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "wasm.exec",
        |mut caller: Caller<'_, VirtualHost>, w: i64, r: i64| handle_wasm_exec(&mut caller, w, r),
    )
}
#[derive(Debug, Clone)]
pub(crate) struct SmtHostState {
    pub(crate) z3_binary: String,
    pub(crate) use_cache: bool,
    pub(crate) timeout_ms: u32,
    pub(crate) offline: bool,
    pub(crate) queries: u64,
    pub(crate) last_report: Option<Result<ProofReport, String>>,
}
impl SmtHostState {
    pub(crate) fn new(cfg: &RunConfig) -> Self {
        Self {
            z3_binary: cfg.smt_z3_binary.clone(),
            use_cache: cfg.smt_use_cache,
            timeout_ms: cfg.smt_timeout_ms,
            offline: cfg.smt_offline,
            queries: 0,
            last_report: None,
        }
    }
}
fn handle_smt_solve(
    caller: &mut Caller<'_, VirtualHost>,
    req_handle: i64,
) -> wasmtime::Result<i64> {
    let req_bytes = read_guest_bytes(caller, req_handle, "smt.solve")?;
    let (z3_binary, use_cache, timeout_ms, offline) = {
        let s = &mut caller.data_mut().smt_state;
        s.queries += 1;
        (s.z3_binary.clone(), s.use_cache, s.timeout_ms, s.offline)
    };
    let outcome = if offline {
        Err("smt.solve disabled in offline mode".to_owned())
    } else {
        execute_smt_request(&req_bytes, z3_binary, use_cache, timeout_ms)
    };
    let (stored, resp) = match outcome {
        Ok((report, bytes)) => (Ok(report), bytes),
        Err(msg) => {
            let err_bytes = encode_exec_error(&msg);
            (Err(msg), err_bytes)
        }
    };
    caller.data_mut().smt_state.last_report = Some(stored);
    alloc_guest_bytes(caller, &resp, "smt.solve")
}
fn execute_smt_request(
    req_bytes: &[u8],
    z3_binary: String,
    use_cache: bool,
    timeout_ms: u32,
) -> Result<(ProofReport, Vec<u8>), String> {
    let mut r = TlvReader::new(req_bytes, "smt.solve");
    let e = |err: RuntimeError| err.to_string();
    let version = r.read_u8().map_err(e)?;
    if version != 1 {
        return Err(format!("unsupported smt.solve protocol version {version}"));
    }
    let raw_targets = r.read_list(4096, TlvReader::read_str).map_err(e)?;
    let targets: Option<BTreeSet<String>> =
        (!raw_targets.is_empty()).then(|| raw_targets.into_iter().collect());
    let bundle = r.read_str().map_err(e)?;
    let cfg = Z3Config {
        binary: z3_binary,
        timeout_ms,
        use_cache,
    };
    let report = prove_smt_bundle_subset("module", &bundle, targets.as_ref(), &cfg)
        .map_err(|err| err.to_string())?;
    let mut w = TlvWriter::with_capacity(17 + report.obligations.len() * 64);
    w.push_u8(0);
    for n in [
        report.proved,
        report.total,
        report.failed,
        report.obligations.len(),
    ] {
        w.push_u32(n);
    }
    for ob in &report.obligations {
        w.push_u8(match ob.status {
            ObligationStatus::Proved => 0,
            ObligationStatus::Counterexample => 1,
            ObligationStatus::Unknown => 2,
        });
        w.push_u32(ob.span.line);
        w.push_u32(ob.span.col);
        for s in [&ob.function, &ob.kind, &ob.description] {
            w.push_u32_str(s);
        }
        if let Some(ce) = ob.counterexample.as_ref() {
            w.push_str_pairs(ce.iter());
        } else {
            w.push_u32(0);
        }
    }
    Ok((report, w.into_vec()))
}

pub(crate) fn register_smt_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    wrap_env(
        linker,
        "smt.solve",
        |mut c: Caller<'_, VirtualHost>, h: i64| handle_smt_solve(&mut c, h),
    )
}
