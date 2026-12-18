//! Capability-confined Z3 SMT solver host runtime (`smt.solve`) for `Effect::Smt`.

use crate::smt::{ObligationStatus, ProofReport, Z3Config, prove_smt_bundle_subset};
use crate::wasm::bridge::{alloc_guest_bytes, read_guest_bytes};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::runtime::VirtualHost;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use std::collections::BTreeSet;
use wasmtime::{Caller, Linker};

const SMT_SOLVE_PROTO_VERSION: u8 = 1;
const MAX_TARGET_FNS: usize = 4096;

/// Host capability state for `(host smt.solve ...)` attached to [`VirtualHost`].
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

fn encode_smt_error(msg: &str) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(5 + msg.len());
    w.push_u8(1);
    w.push_u32_str(msg);
    w.into_vec()
}

fn handle_smt_solve(
    caller: &mut Caller<'_, VirtualHost>,
    req_handle: i64,
) -> wasmtime::Result<i64> {
    let req_bytes = read_guest_bytes(caller, req_handle, "smt.solve")?;
    let (z3_binary, use_cache, timeout_ms, offline) = {
        let smt = &mut caller.data_mut().smt_state;
        smt.queries += 1;
        (
            smt.z3_binary.clone(),
            smt.use_cache,
            smt.timeout_ms,
            smt.offline,
        )
    };

    if offline {
        let msg = "smt.solve disabled in offline mode".to_owned();
        caller.data_mut().smt_state.last_report = Some(Err(msg.clone()));
        return alloc_guest_bytes(caller, &encode_smt_error(&msg), "smt.solve");
    }

    let resp = match execute_smt_request(&req_bytes, z3_binary, use_cache, timeout_ms) {
        Ok((report, bytes)) => {
            caller.data_mut().smt_state.last_report = Some(Ok(report));
            bytes
        }
        Err(msg) => {
            caller.data_mut().smt_state.last_report = Some(Err(msg.clone()));
            encode_smt_error(&msg)
        }
    };
    alloc_guest_bytes(caller, &resp, "smt.solve")
}

fn execute_smt_request(
    req_bytes: &[u8],
    z3_binary: String,
    use_cache: bool,
    timeout_ms: u32,
) -> Result<(ProofReport, Vec<u8>), String> {
    let mut r = TlvReader::new(req_bytes, "smt.solve");
    let version = r.read_u8().map_err(|e| e.to_string())?;
    if version != SMT_SOLVE_PROTO_VERSION {
        return Err(format!("unsupported smt.solve protocol version {version}"));
    }
    let target_cnt = r.read_u32().map_err(|e| e.to_string())?;
    if target_cnt > MAX_TARGET_FNS {
        return Err(format!(
            "smt.solve target filter count {target_cnt} exceeds limit"
        ));
    }
    let targets = if target_cnt == 0 {
        None
    } else {
        let mut set = BTreeSet::new();
        for _ in 0..target_cnt {
            set.insert(r.read_str().map_err(|e| e.to_string())?);
        }
        Some(set)
    };
    let bundle = r.read_str().map_err(|e| e.to_string())?;

    let cfg = Z3Config {
        binary: z3_binary,
        timeout_ms,
        use_cache,
    };
    let report = prove_smt_bundle_subset("module", &bundle, targets.as_ref(), &cfg)
        .map_err(|e| e.to_string())?;

    let mut w = TlvWriter::with_capacity(17 + report.obligations.len() * 64);
    w.push_u8(0);
    w.push_u32(report.proved);
    w.push_u32(report.total);
    w.push_u32(report.failed);
    w.push_u32(report.obligations.len());
    for ob in &report.obligations {
        let status_byte = match ob.status {
            ObligationStatus::Proved => 0u8,
            ObligationStatus::Counterexample => 1u8,
            ObligationStatus::Unknown => 2u8,
        };
        w.push_u8(status_byte);
        w.push_u32(ob.span.line);
        w.push_u32(ob.span.col);
        w.push_u32_str(&ob.function);
        w.push_u32_str(&ob.kind);
        w.push_u32_str(&ob.description);
        if let Some(ce) = &ob.counterexample {
            w.push_u32(ce.len());
            for (k, v) in ce {
                w.push_u32_str(k);
                w.push_u32_str(v);
            }
        } else {
            w.push_u32(0);
        }
    }
    if let Some(tel) = &report.telemetry {
        w.push_u8(1);
        w.push_raw(&tel.pool_used.to_le_bytes());
        w.push_raw(&tel.pool_cap.to_le_bytes());
        w.push_u8(tel.pool_pct);
        w.push_raw(&tel.total_ms.to_le_bytes());
        w.push_u32(tel.per_fn.len());
        for f in &tel.per_fn {
            w.push_u32_str(&f.function);
            w.push_u32(f.obligations);
            w.push_u32(f.proved);
            w.push_raw(&f.elapsed_ms.to_le_bytes());
            w.push_raw(&f.max_obligation_ms.to_le_bytes());
        }
    }
    Ok((report, w.into_vec()))
}

/// Registers the capability-confined `smt.solve` host import on `linker`.
pub(crate) fn register_smt_host_fns(linker: &mut Linker<VirtualHost>) -> Result<(), RuntimeError> {
    linker
        .func_wrap(
            "env",
            "smt.solve",
            |mut caller: Caller<'_, VirtualHost>, req_handle: i64| -> wasmtime::Result<i64> {
                handle_smt_solve(&mut caller, req_handle)
            },
        )
        .map_err(|e| RuntimeError::Wasmtime(e.to_string()))?;
    Ok(())
}
