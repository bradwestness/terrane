//! Thin native bridge delegating WebAssembly Component Model binary emission
//! (`\0asm\x0d\x00\x01\x00`) to the self-hosted `cli.wasm::component_emit` pass
//! (`plates/cli/component/{abi,caps,wasm_ops,lift,builder,emit}.trn.v.md`) and
//! validating the emitted binary with `wasmparser`.

use crate::ir::{Module as IrModule, Type};
use crate::wasm::host_config::{RunConfig, RuntimeError};
use crate::wasm::tlv::TlvWriter;
use crate::wasm::typed_val::classify_value_structs;
use crate::wasm::{BOOTSTRAP_CLI_WASM, OutputKind, run_wasm_with_bytes};
use wasmparser::{Validator, WasmFeatures};

fn push_type_tag(w: &mut TlvWriter, ty: &Type) {
    match ty {
        Type::Unit => w.push_u8(0),
        Type::Bool => w.push_u8(1),
        Type::I32 => w.push_u8(2),
        Type::I64 => w.push_u8(3),
        Type::Bytes => w.push_u8(4),
        Type::Buf => w.push_u8(5),
        Type::F64 => w.push_u8(6),
        Type::Named(name) => {
            w.push_u8(7);
            w.push_u32_str(name);
        }
    }
}

fn encode_emit_request(core_wasm: &[u8], module_ir: &IrModule) -> Vec<u8> {
    let val_structs = classify_value_structs(module_ir);
    let mut w = TlvWriter::with_capacity(core_wasm.len() + 256);
    w.push_u32_bytes(core_wasm);

    w.push_u32(module_ir.structs.len());
    for st in &module_ir.structs {
        w.push_u32_str(&st.name);
        w.push_u8(u8::from(val_structs.contains(st.name.as_str())));
        w.push_u32(st.fields.len());
        for f in &st.fields {
            w.push_u32_str(&f.name);
            push_type_tag(&mut w, &f.ty);
        }
    }

    w.push_u32(module_ir.enums.len());
    for en in &module_ir.enums {
        w.push_u32_str(&en.name);
        w.push_u32(en.variants.len());
        for v in &en.variants {
            w.push_u32_str(&v.name);
            w.push_u32(v.fields.len());
            for fty in &v.fields {
                push_type_tag(&mut w, fty);
            }
        }
    }

    w.push_u32(module_ir.functions.len());
    for f in &module_ir.functions {
        w.push_u32_str(&f.name);
        w.push_u32(f.params.len());
        for p in &f.params {
            w.push_u32_str(&p.name);
            push_type_tag(&mut w, &p.ty);
        }
        push_type_tag(&mut w, &f.ret);
    }
    w.into_vec()
}

/// Wraps a validated Terrane Core Wasm binary (`core_wasm`) and its `module_ir` into a
/// standards-compliant, `wasmparser`-validated WebAssembly Component Model binary
/// (`\0asm\x0d\x00\x01\x00`) via self-hosted `cli.wasm::component_emit`.
pub fn emit_component(core_wasm: &[u8], module_ir: &IrModule) -> Result<Vec<u8>, RuntimeError> {
    let req = encode_emit_request(core_wasm, module_ir);
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        "component_emit",
        &req,
        &[],
        OutputKind::Bytes,
        &cfg,
    )?;
    let out = run.output_bytes.unwrap_or_default();
    let comp = match out.first().copied() {
        Some(0) => out[1..].to_vec(),
        Some(_) => {
            return Err(RuntimeError::Wasmtime(
                String::from_utf8_lossy(&out[1..]).into_owned(),
            ));
        }
        None => {
            return Err(RuntimeError::Wasmtime(
                "cli.wasm::component_emit returned empty response".to_owned(),
            ));
        }
    };
    let mut validator = Validator::new_with_features(WasmFeatures::all());
    validator
        .validate_all(&comp)
        .map_err(|e| RuntimeError::Wasmtime(format!("invalid component binary: {e}")))?;
    Ok(comp)
}
