//! Capability-confined nested Wasmtime execution host runtime (`wasm.exec`, protocol v1 raw & v2 typed).

use crate::ir::Module as IrModule;
use crate::wasm::bridge::{
    OutputKind, WasmArg, alloc_guest_bytes, encode_i64_slice, read_guest_bytes, run_wasm_args,
};
use crate::wasm::host_config::{RunConfig, RuntimeError, SimHttpResponse};
use crate::wasm::runtime::VirtualHost;
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::typed_bridge::run_wasm_typed;
use crate::wasm::typed_val::{decode_typed_val_tlv, encode_typed_val_tlv};
use std::collections::BTreeMap;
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

fn encode_exec_error(msg: &str) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(5 + msg.len());
    w.push_u8(1);
    w.push_u32_str(msg);
    w.into_vec()
}

fn attenuate_child_mask(parent_mask: Option<u16>, requested_mask: i64) -> u16 {
    let parent_bits = parent_mask.unwrap_or(ALL_CAP_BITS);
    if requested_mask < 0 {
        parent_bits & !CAP_META_MASK
    } else {
        parent_bits & (u16::try_from(requested_mask).unwrap_or(0) & ALL_CAP_BITS)
    }
}

fn run_v1_exec(
    wasm_bytes: &[u8],
    req_bytes: &[u8],
    depth: u8,
    max_fuel: u64,
    parent_mask: Option<u16>,
) -> Result<Vec<u8>, String> {
    let mut r = TlvReader::new(req_bytes, "wasm.exec");
    let e = |err: RuntimeError| err.to_string();
    let version = r.read_u8().map_err(e)?;
    if version != WASM_EXEC_PROTO_V1 {
        return Err(format!("unsupported wasm.exec protocol version {version}"));
    }
    let fn_name = r.read_str().map_err(e)?;
    let out_kind_tag = r.read_u8().map_err(e)?;
    let out_kind = match out_kind_tag {
        0 => OutputKind::Scalar,
        1 => OutputKind::Bytes,
        2 => OutputKind::I64Buf,
        other => return Err(format!("invalid wasm.exec output kind {other}")),
    };
    let flags = r.read_u8().map_err(e)?;
    let req_fuel = u64::try_from(r.read_i64().map_err(e)?).unwrap_or(0);
    let requested_mask = r.read_i64().map_err(e)?;
    let arg_count = r.read_u32().map_err(e)?;
    if arg_count > MAX_ARGS {
        return Err(format!(
            "wasm.exec arg count {arg_count} exceeds limit {MAX_ARGS}"
        ));
    }
    let mut decoded = Vec::with_capacity(arg_count);
    for _ in 0..arg_count {
        match r.read_u8().map_err(e)? {
            0 => decoded.push(DecodedArg::Scalar(r.read_i64().map_err(e)?)),
            1 => decoded.push(DecodedArg::Bytes(r.read_bytes().map_err(e)?)),
            2 => {
                let wc = r.read_u32().map_err(e)?;
                let blen = wc
                    .checked_mul(8)
                    .ok_or_else(|| "i64 buf length overflow".to_owned())?;
                let words = r
                    .take(blen)
                    .map_err(e)?
                    .as_chunks::<8>()
                    .0
                    .iter()
                    .map(|&c| i64::from_le_bytes(c))
                    .collect();
                decoded.push(DecodedArg::I64Buf(words));
            }
            other => return Err(format!("unknown wasm.exec arg kind {other}")),
        }
    }
    let wasm_args: Vec<WasmArg<'_>> = decoded
        .iter()
        .map(|a| match a {
            DecodedArg::Scalar(v) => WasmArg::Scalar(*v),
            DecodedArg::Bytes(b) => WasmArg::Bytes(b),
            DecodedArg::I64Buf(w) => WasmArg::I64Buf(w),
        })
        .collect();
    let child_cfg = RunConfig {
        fuel_limit: if req_fuel == 0 {
            max_fuel
        } else {
            req_fuel.min(max_fuel)
        },
        allowed_effects_mask: Some(attenuate_child_mask(parent_mask, requested_mask)),
        wasm_exec_depth: depth.saturating_add(1),
        wasm_exec_max_fuel: max_fuel,
        ..RunConfig::default()
    };
    let run = run_wasm_args(wasm_bytes, &fn_name, &wasm_args, out_kind, &child_cfg).map_err(e)?;
    let payload = match out_kind {
        OutputKind::Bytes => {
            let bytes = run.output_bytes.unwrap_or_default();
            if (flags & FLAG_VALIDATE_WASM_OUTPUT) != 0 && !bytes.is_empty() {
                wasmparser::Validator::new()
                    .validate_all(&bytes)
                    .map_err(|err| format!("invalid emitted wasm: {err}"))?;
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
) -> Result<Vec<u8>, String> {
    let mut r = TlvReader::new(req_bytes, "wasm.exec.v2");
    let e = |err: RuntimeError| err.to_string();
    let _ver = r.read_u8().map_err(e)?;
    let fn_name = r.read_str().map_err(e)?;
    let req_fuel = u64::try_from(r.read_i64().map_err(e)?).unwrap_or(0);
    let requested_mask = r.read_i64().map_err(e)?;
    let vhost_flags = r.read_u8().map_err(e)?;
    let seed = r.read_u64().map_err(e)?;
    let start_clock = r.read_i64().map_err(e)?;
    let db_entries = r.read_bytes_map(MAX_VHOST_ENTRIES).map_err(e)?;
    let fs_files = r.read_bytes_map(MAX_VHOST_ENTRIES).map_err(e)?;
    let hcnt = r.read_u32().map_err(e)?;
    if hcnt > MAX_VHOST_ENTRIES {
        return Err(format!("wasm.exec v2 http mock count {hcnt} exceeds limit"));
    }
    let mut http_routes = BTreeMap::new();
    for _ in 0..hcnt {
        let key = r.read_str().map_err(e)?;
        let status = u16::try_from(r.read_u16().map_err(e)?).unwrap_or(200);
        http_routes.insert(
            key,
            SimHttpResponse::with_status(status, r.read_bytes().map_err(e)?),
        );
    }
    let arg_cnt = r.read_u32().map_err(e)?;
    if arg_cnt > MAX_TYPED_ARGS {
        return Err(format!("wasm.exec v2 arg count {arg_cnt} exceeds limit"));
    }
    let mut pos = r.pos();
    let mut args = Vec::with_capacity(arg_cnt);
    for _ in 0..arg_cnt {
        args.push(decode_typed_val_tlv(req_bytes, &mut pos).map_err(e)?);
    }
    let mut child_cfg = RunConfig {
        fuel_limit: if req_fuel == 0 {
            DEFAULT_CHILD_FUEL
        } else {
            req_fuel
        }
        .min(max_fuel),
        allowed_effects_mask: Some(attenuate_child_mask(parent_mask, requested_mask)),
        wasm_exec_depth: depth.saturating_add(1),
        wasm_exec_max_fuel: max_fuel,
        db_entries,
        fs_files,
        http_routes,
        ..RunConfig::default()
    };
    if (vhost_flags & VHOST_FLAG_SEED) != 0 {
        child_cfg.seed = seed;
    }
    if (vhost_flags & VHOST_FLAG_CLOCK) != 0 {
        child_cfg.start_clock = start_clock;
        child_cfg.clock_step = 0;
    } else if (vhost_flags & VHOST_FLAG_CLOCK_START) != 0 {
        child_cfg.start_clock = start_clock;
    }
    let res = run_wasm_typed(wasm_bytes, module_ir, &fn_name, &args, &child_cfg).map_err(e)?;
    let mut ret_tlv = Vec::with_capacity(32);
    encode_typed_val_tlv(&res.return_val, &mut ret_tlv).map_err(e)?;
    let mut w = TlvWriter::with_capacity(64 + ret_tlv.len() + res.stdout.len());
    w.push_u8(0);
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
                .unwrap_or_else(|msg| encode_exec_error(&msg)),
            None => encode_exec_error("wasm.exec v2 requires wasm_exec_typed_module on RunConfig"),
        }
    } else {
        run_v1_exec(&wasm_bytes, &req_bytes, depth, max_fuel, parent_mask)
            .unwrap_or_else(|msg| encode_exec_error(&msg))
    };
    alloc_guest_bytes(caller, &resp, "wasm.exec")
}

pub(crate) fn register_wasm_exec_host_fns(
    linker: &mut Linker<VirtualHost>,
) -> Result<(), RuntimeError> {
    crate::wasm::runtime::wrap_env(
        linker,
        "wasm.exec",
        |mut caller: Caller<'_, VirtualHost>, w: i64, r: i64| handle_wasm_exec(&mut caller, w, r),
    )
}
