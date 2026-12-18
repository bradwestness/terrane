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

/// Standard 8-byte WebAssembly Component Model preamble (`\0asm`, version 13, layer 1).
pub const COMPONENT_PREAMBLE: [u8; 8] = [0x00, 0x61, 0x73, 0x6D, 0x0D, 0x00, 0x01, 0x00];

/// Returns `true` iff `bytes` begins with the WebAssembly Component Model preamble.
#[must_use]
pub fn is_wasm_component(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..8] == COMPONENT_PREAMBLE
}

/// Converts a Terrane identifier into a valid WIT kebab-case identifier.
#[must_use]
pub fn to_wit_kebab(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 4);
    let bytes = raw.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_uppercase() {
            if i > 0
                && (bytes[i - 1].is_ascii_lowercase() || bytes[i - 1].is_ascii_digit())
                && !out.ends_with('-')
            {
                out.push('-');
            }
            out.push(b.to_ascii_lowercase() as char);
        } else if b.is_ascii_lowercase() || b.is_ascii_digit() {
            out.push(b as char);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        out.push('x');
    } else if out.as_bytes()[0].is_ascii_digit() {
        out.insert_str(0, "v-");
    }
    out
}

/// Runtime capability metadata for a Canonical WIT host import checked by `component_rt`.
#[derive(Debug, Clone, Copy)]
pub struct HostCapInfo {
    /// Capability bitmask (matches `crate::wasm::sandbox::import_capability`).
    pub cap_bit: u16,
    /// Human-readable capability name.
    pub cap_name: &'static str,
}

/// Looks up the runtime capability bit and name for a Canonical WIT host import name.
#[must_use]
pub fn lookup_host_cap_by_wit(wit_name: &str) -> Option<HostCapInfo> {
    let (cap_bit, cap_name) = match wit_name {
        "io-write-i64" | "io-write-bytes" => (2, "io"),
        "clock-now" => (4, "clock"),
        "rng-next-i64" => (8, "rng"),
        "async-sleep-ms" | "async-yield" | "chan-new" | "chan-send" | "chan-recv"
        | "chan-close" | "chan-len" | "chan-is-closed" => (16, "async"),
        "fs-exists" | "fs-read-bytes" | "fs-write-bytes" | "fs-delete" => (32, "fs"),
        "http-get" | "http-post" | "http-last-status" => (64, "http"),
        "db-has" | "db-get" | "db-put" | "db-delete" => (128, "db"),
        "net-connect" | "net-send" | "net-recv" | "net-close" => (256, "net"),
        _ => return None,
    };
    Some(HostCapInfo { cap_bit, cap_name })
}

fn validate_component(bytes: &[u8], label: &str) -> Result<(), RuntimeError> {
    Validator::new_with_features(WasmFeatures::all())
        .validate_all(bytes)
        .map_err(|e| RuntimeError::Wasmtime(format!("{label}: {e}")))?;
    Ok(())
}

fn call_component_cli(export: &str, req: &[u8], label: &str) -> Result<Vec<u8>, RuntimeError> {
    let cfg = RunConfig {
        fuel_limit: 2_000_000_000,
        ..RunConfig::default()
    };
    let out = run_wasm_with_bytes(
        BOOTSTRAP_CLI_WASM,
        export,
        req,
        &[],
        OutputKind::Bytes,
        &cfg,
    )?
    .output_bytes
    .unwrap_or_default();
    let comp = match out.first().copied() {
        Some(0) => out[1..].to_vec(),
        Some(_) => {
            return Err(RuntimeError::Wasmtime(
                String::from_utf8_lossy(&out[1..]).into_owned(),
            ));
        }
        None => {
            return Err(RuntimeError::Wasmtime(format!(
                "cli.wasm::{export} returned empty response"
            )));
        }
    };
    validate_component(&comp, label)?;
    Ok(comp)
}

/// Wraps a validated Terrane Core Wasm binary (`core_wasm`) and its `module_ir` into a
/// standards-compliant, `wasmparser`-validated WebAssembly Component Model binary.
pub fn emit_component(core_wasm: &[u8], module_ir: &IrModule) -> Result<Vec<u8>, RuntimeError> {
    call_component_cli(
        "component_emit",
        &encode_emit_request(core_wasm, module_ir),
        "invalid component binary",
    )
}

/// Composes `consumer` with one or more named `providers` into a single standalone,
/// `wasmparser`-validated WebAssembly Component binary.
pub fn compose_components(
    consumer: &[u8],
    providers: &[(&str, &[u8])],
) -> Result<Vec<u8>, RuntimeError> {
    validate_component(consumer, "invalid input component")?;
    let mut cap = 8 + consumer.len();
    for &(alias, bytes) in providers {
        validate_component(bytes, "invalid input component")?;
        cap += 8 + alias.len() + bytes.len();
    }
    let mut w = TlvWriter::with_capacity(cap);
    w.push_u32_bytes(consumer);
    w.push_u32(providers.len());
    for &(alias, bytes) in providers {
        w.push_u32_str(alias);
        w.push_u32_bytes(bytes);
    }
    call_component_cli(
        "component_compose",
        &w.into_vec(),
        "invalid composed component",
    )
}
