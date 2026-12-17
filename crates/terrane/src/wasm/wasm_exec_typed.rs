//! Protocol v2 (`TypedVal` + virtual-host state) extension for capability-confined nested
//! Wasmtime execution (`wasm.exec`).

use crate::ir::Module as IrModule;
use crate::wasm::host_config::{RunConfig, SimHttpResponse};
use crate::wasm::self_host_prop::{decode_typed_val_tlv, encode_typed_val_tlv};
use crate::wasm::tlv::{TlvReader, TlvWriter};
use crate::wasm::typed_bridge::run_wasm_typed;
use crate::wasm::wasm_exec_rt::{DEFAULT_CHILD_FUEL, attenuate_child_mask, encode_exec_error};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Protocol version byte selecting typed `TypedVal` + virtual-host execution on `wasm.exec`.
pub(crate) const WASM_EXEC_PROTO_TYPED: u8 = 2;

const MAX_TYPED_ARGS: usize = 32;
const MAX_VHOST_ENTRIES: usize = 256;
const VHOST_FLAG_SEED: u8 = 1;
const VHOST_FLAG_CLOCK: u8 = 2;
const VHOST_FLAG_CLOCK_START: u8 = 4;

/// Executes a v2 typed `wasm.exec` request against `wasm_bytes` using the host-attached `IrModule`.
pub(crate) fn handle_typed_exec(
    wasm_bytes: &[u8],
    req_bytes: &[u8],
    typed_module: Option<&Arc<IrModule>>,
    depth: u8,
    max_fuel: u64,
    parent_mask: Option<u16>,
) -> Vec<u8> {
    let Some(module_ir) = typed_module else {
        return encode_exec_error("wasm.exec v2 requires wasm_exec_typed_module on RunConfig");
    };
    match run_typed_exec(
        wasm_bytes,
        req_bytes,
        module_ir,
        depth,
        max_fuel,
        parent_mask,
    ) {
        Ok(resp) => resp,
        Err(msg) => encode_exec_error(&msg),
    }
}

fn run_typed_exec(
    wasm_bytes: &[u8],
    req_bytes: &[u8],
    module_ir: &IrModule,
    depth: u8,
    max_fuel: u64,
    parent_mask: Option<u16>,
) -> Result<Vec<u8>, String> {
    let mut r = TlvReader::new(req_bytes, "wasm.exec.v2");
    let map_e = |e: crate::wasm::RuntimeError| e.to_string();
    let version = r.read_u8().map_err(map_e)?;
    if version != WASM_EXEC_PROTO_TYPED {
        return Err(format!("expected wasm.exec v2, got {version}"));
    }
    let fn_name = r.read_str().map_err(map_e)?;
    let fuel_raw = r.read_i64().map_err(map_e)?;
    let requested_mask = r.read_i64().map_err(map_e)?;
    let vhost_flags = r.read_u8().map_err(map_e)?;
    let seed = r.read_u64().map_err(map_e)?;
    let start_clock = r.read_i64().map_err(map_e)?;

    let db_entries = read_kv_bytes(&mut r)?;
    let fs_files = read_kv_bytes(&mut r)?;
    let http_routes = read_http_mocks(&mut r)?;

    let arg_cnt = r.read_u32().map_err(map_e)?;
    if arg_cnt > MAX_TYPED_ARGS {
        return Err(format!("wasm.exec v2 arg count {arg_cnt} exceeds limit"));
    }
    let mut pos = r.pos();
    let mut args = Vec::with_capacity(arg_cnt);
    for _ in 0..arg_cnt {
        args.push(decode_typed_val_tlv(req_bytes, &mut pos).map_err(map_e)?);
    }

    let req_fuel = u64::try_from(fuel_raw).unwrap_or(0);
    let fuel_limit = if req_fuel == 0 {
        DEFAULT_CHILD_FUEL
    } else {
        req_fuel
    }
    .min(max_fuel);

    let mut child_cfg = RunConfig {
        fuel_limit,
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

    let res = run_wasm_typed(wasm_bytes, module_ir, &fn_name, &args, &child_cfg)
        .map_err(|e| e.to_string())?;
    let mut ret_tlv = Vec::with_capacity(32);
    encode_typed_val_tlv(&res.return_val, &mut ret_tlv).map_err(map_e)?;

    let mut w = TlvWriter::with_capacity(64 + ret_tlv.len() + res.stdout.len());
    w.push_u8(0);
    w.push_i64(i64::from_ne_bytes(res.fuel_consumed.to_ne_bytes()));
    w.push_u32(usize::try_from(res.arena_bytes_used).unwrap_or(usize::MAX));
    w.push_i64(res.final_clock);
    w.push_u32_bytes(&ret_tlv);
    w.push_u32_str(&res.stdout);
    write_kv_bytes(&mut w, &res.db_entries);
    write_kv_bytes(&mut w, &res.fs_files);
    w.push_u32(res.http_log.len());
    for req in &res.http_log {
        w.push_u32_str(&req.method);
        w.push_u32_str(&req.url);
        w.push_u32_bytes(&req.body);
    }
    Ok(w.into_vec())
}

fn read_kv_bytes(r: &mut TlvReader<'_>) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let map_e = |e: crate::wasm::RuntimeError| e.to_string();
    let cnt = r.read_u32().map_err(map_e)?;
    if cnt > MAX_VHOST_ENTRIES {
        return Err(format!(
            "wasm.exec v2 vhost entry count {cnt} exceeds limit"
        ));
    }
    let mut map = BTreeMap::new();
    for _ in 0..cnt {
        let k = r.read_str().map_err(map_e)?;
        let v = r.read_bytes().map_err(map_e)?;
        map.insert(k, v);
    }
    Ok(map)
}

fn read_http_mocks(r: &mut TlvReader<'_>) -> Result<BTreeMap<String, SimHttpResponse>, String> {
    let map_e = |e: crate::wasm::RuntimeError| e.to_string();
    let cnt = r.read_u32().map_err(map_e)?;
    if cnt > MAX_VHOST_ENTRIES {
        return Err(format!("wasm.exec v2 http mock count {cnt} exceeds limit"));
    }
    let mut map = BTreeMap::new();
    for _ in 0..cnt {
        let key = r.read_str().map_err(map_e)?;
        let status = u16::try_from(r.read_u16().map_err(map_e)?).unwrap_or(200);
        let body = r.read_bytes().map_err(map_e)?;
        map.insert(key, SimHttpResponse::with_status(status, body));
    }
    Ok(map)
}

fn write_kv_bytes(w: &mut TlvWriter, map: &BTreeMap<String, Vec<u8>>) {
    w.push_u32(map.len());
    for (k, v) in map {
        w.push_u32_str(k);
        w.push_u32_bytes(v);
    }
}
