//! Typed host value data model (`TypedVal`) and execution result (`TypedRunResult`)
//! for the general Host ↔ WebAssembly marshalling bridge.

use crate::wasm::host_config::SimHttpRequest;
use serde::{Deserialize, Serialize};
use std::fmt;

/// A typed host value passed into or decoded back from a Terrane WebAssembly export.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypedVal {
    /// Signed 64-bit integer.
    I64(i64),
    /// Signed 32-bit integer.
    I32(i32),
    /// Boolean value.
    Bool(bool),
    /// Empty unit value.
    Unit,
    /// Byte buffer (`bytes`).
    Bytes(Vec<u8>),
    /// 64-bit integer buffer (`buf`).
    Buf(Vec<i64>),
    /// Tagged enum variant (unit or payload-carrying).
    Enum {
        /// Variant name (e.g. `"Pending"`, `"Applied"`, `"Ok"`).
        variant: String,
        /// Positional payload fields (empty for unit variants).
        fields: Vec<Self>,
    },
    /// Fixed-layout struct value with named fields.
    Struct {
        /// Optional struct type name (e.g. `"Point"`).
        name: Option<String>,
        /// Ordered `(field_name, value)` pairs.
        fields: Vec<(String, Self)>,
    },
}

impl fmt::Display for TypedVal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I64(v) => write!(f, "{v}"),
            Self::I32(v) => write!(f, "{v}"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Unit => f.write_str("unit"),
            Self::Bytes(b) => match std::str::from_utf8(b) {
                Ok(s) => write!(f, "{s:?}"),
                Err(_) => write!(f, "b{b:02x?}"),
            },
            Self::Buf(v) => write!(f, "{v:?}"),
            Self::Enum { variant, fields } if fields.is_empty() => f.write_str(variant),
            Self::Enum { variant, fields } => {
                let inner: Vec<String> = fields.iter().map(ToString::to_string).collect();
                write!(f, "{variant}({})", inner.join(", "))
            }
            Self::Struct { name, fields } => {
                if let Some(n) = name {
                    write!(f, "{n} ")?;
                }
                let inner: Vec<String> = fields.iter().map(|(k, v)| format!("{k}: {v}")).collect();
                write!(f, "{{ {} }}", inner.join(", "))
            }
        }
    }
}

/// Deterministic execution result from [`crate::wasm::run_wasm_typed`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedRunResult {
    /// Exported function name invoked.
    pub function: String,
    /// Decoded typed return value.
    pub return_val: TypedVal,
    /// Exact Wasm instruction fuel consumed by guest execution.
    pub fuel_consumed: u64,
    /// Captured `io.write_i64` outputs.
    pub io_log: Vec<i64>,
    /// Captured UTF-8 `io.write_bytes` stdout output.
    pub stdout: String,
    /// Linear-memory bytes bump-allocated by the guest call (excluding host arg marshalling).
    pub arena_bytes_used: u32,
    /// Number of `fs.read_bytes` calls executed.
    #[serde(default)]
    pub fs_reads: u64,
    /// Number of successful `fs.write_bytes` / `fs.delete` calls executed.
    #[serde(default)]
    pub fs_writes: u64,
    /// Final deterministic virtual filesystem snapshot after execution.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub fs_files: std::collections::BTreeMap<String, Vec<u8>>,
    /// Number of `http.get` / `http.post` calls executed.
    #[serde(default)]
    pub http_requests: u64,
    /// Number of blocked HTTP calls.
    #[serde(default)]
    pub http_blocked: u64,
    /// Ordered log of outbound virtual HTTP requests dispatched during execution.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub http_log: Vec<SimHttpRequest>,
    /// Number of `db.get` calls executed.
    #[serde(default)]
    pub db_reads: u64,
    /// Number of successful `db.put` / `db.delete` calls executed.
    #[serde(default)]
    pub db_writes: u64,
    /// Number of blocked database operations.
    #[serde(default)]
    pub db_blocked: u64,
    /// Final deterministic virtual database snapshot after execution.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub db_entries: std::collections::BTreeMap<String, Vec<u8>>,
    /// Number of successful `chan.send` stream pushes executed.
    #[serde(default)]
    pub chan_sends: u64,
    /// Number of successful `chan.recv` stream pops executed.
    #[serde(default)]
    pub chan_recvs: u64,
    /// Number of backpressure/closed/oversized rejections on `chan.send`.
    #[serde(default)]
    pub chan_backpressure: u64,
    /// Number of successful `net.connect` calls executed.
    #[serde(default)]
    pub net_connects: u64,
    /// Number of delivered `net.send` frames.
    #[serde(default)]
    pub net_sends: u64,
    /// Number of received `net.recv` frames.
    #[serde(default)]
    pub net_recvs: u64,
    /// Number of `net.send` frames dropped by deterministic DST fault injection.
    #[serde(default)]
    pub net_drops: u64,
    /// Number of `SimNet` calls blocked by address confinement or offline mode.
    #[serde(default)]
    pub net_blocked: u64,
    /// Final deterministic virtual clock value (ms) after execution.
    #[serde(default)]
    pub final_clock: i64,
}

pub(crate) fn low_i32(v: i64) -> i32 {
    let bytes = v.to_le_bytes();
    i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

pub(crate) fn slot_to_val(ty: &crate::ir::Type, slot: i64) -> wasmtime::Val {
    match ty {
        crate::ir::Type::I32 | crate::ir::Type::Bool => wasmtime::Val::I32(low_i32(slot)),
        _ => wasmtime::Val::I64(slot),
    }
}

pub(crate) const fn val_to_i64(val: &wasmtime::Val) -> i64 {
    match val {
        wasmtime::Val::I64(v) => *v,
        wasmtime::Val::I32(v) => *v as i64,
        _ => 0,
    }
}

/// Classifies structs eligible for Terrane's zero-allocation WebAssembly 2.0 multi-value ABI
/// (`1..=8` scalar fields, non-nested, not used as an enum payload, and never passed `mut`).
pub(crate) fn classify_value_structs(
    module_ir: &crate::ir::Module,
) -> std::collections::BTreeSet<&str> {
    use crate::ir::{ParamMode, Type};
    use std::collections::BTreeSet;

    let unit_enums: BTreeSet<&str> = module_ir
        .enums
        .iter()
        .filter(|e| !e.has_payload())
        .map(|e| e.name.as_str())
        .collect();
    let mut eligible: BTreeSet<&str> = module_ir
        .structs
        .iter()
        .filter(|st| {
            (1..=8).contains(&st.fields.len())
                && st.fields.iter().all(|f| match &f.ty {
                    Type::I32 | Type::I64 | Type::Bool => true,
                    Type::Named(n) => unit_enums.contains(n.as_str()),
                    _ => false,
                })
        })
        .map(|st| st.name.as_str())
        .collect();
    let excluded = module_ir
        .structs
        .iter()
        .flat_map(|s| s.fields.iter().map(|f| &f.ty))
        .chain(
            module_ir
                .enums
                .iter()
                .flat_map(|e| e.variants.iter().flat_map(|v| &v.fields)),
        )
        .chain(module_ir.functions.iter().flat_map(|f| {
            f.params
                .iter()
                .filter(|p| p.mode == ParamMode::Mut)
                .map(|p| &p.ty)
        }));
    for ty in excluded {
        if let Type::Named(n) = ty {
            eligible.remove(n.as_str());
        }
    }
    eligible
}

const TLV_INT: u8 = 1;
const TLV_BOOL: u8 = 2;
const TLV_UNIT: u8 = 3;
const TLV_BYTES: u8 = 4;
const TLV_BUF: u8 = 5;
const TLV_STRUCT: u8 = 6;
const TLV_ENUM: u8 = 7;

pub(crate) fn write_typed_val(w: &mut crate::wasm::tlv::TlvWriter, val: &TypedVal) {
    match val {
        TypedVal::I64(v) => {
            w.push_u8(TLV_INT);
            w.push_i64(*v);
        }
        TypedVal::I32(v) => {
            w.push_u8(TLV_INT);
            w.push_i64(i64::from(*v));
        }
        TypedVal::Bool(b) => {
            w.push_u8(TLV_BOOL);
            w.push_u8(u8::from(*b));
        }
        TypedVal::Unit => w.push_u8(TLV_UNIT),
        TypedVal::Bytes(b) => {
            w.push_u8(TLV_BYTES);
            w.push_u32_bytes(b);
        }
        TypedVal::Buf(b) => {
            w.push_u8(TLV_BUF);
            w.push_u32(b.len());
            for &v in b {
                w.push_i64(v);
            }
        }
        TypedVal::Struct { name, fields } => {
            w.push_u8(TLV_STRUCT);
            w.push_u32_str(name.as_deref().unwrap_or(""));
            w.push_u32(fields.len());
            for (k, v) in fields {
                w.push_u32_str(k);
                write_typed_val(w, v);
            }
        }
        TypedVal::Enum { variant, fields } => {
            w.push_u8(TLV_ENUM);
            w.push_u32_str(variant);
            w.push_u32(fields.len());
            for v in fields {
                write_typed_val(w, v);
            }
        }
    }
}

/// Decodes a [`TypedVal`] from canonical self-hosted TLV bytes (`spec_wire` skips the `is_b_lit` byte on `Bytes` and accepts tag `8` for `@file`).
pub(crate) fn decode_typed_val_reader(
    r: &mut crate::wasm::tlv::TlvReader<'_>,
    spec_wire: bool,
) -> Result<TypedVal, crate::wasm::runtime::RuntimeError> {
    match r.read_u8()? {
        TLV_INT => Ok(TypedVal::I64(r.read_i64()?)),
        TLV_BOOL => Ok(TypedVal::Bool(r.read_u8()? != 0)),
        TLV_UNIT => Ok(TypedVal::Unit),
        TLV_BYTES => {
            if spec_wire {
                let _ = r.read_u8()?;
            }
            Ok(TypedVal::Bytes(r.read_bytes()?))
        }
        8 if spec_wire => Ok(TypedVal::Bytes(r.read_bytes()?)),
        TLV_BUF => {
            let cnt = r.read_u32()?;
            let mut out = Vec::with_capacity(cnt.min(r.remaining() / 8));
            for _ in 0..cnt {
                if spec_wire {
                    let etag = r.read_u8()?;
                    if etag != TLV_INT {
                        return Err(crate::wasm::runtime::RuntimeError::Wasmtime(format!(
                            "unexpected buf element tag {etag}"
                        )));
                    }
                }
                out.push(r.read_i64()?);
            }
            Ok(TypedVal::Buf(out))
        }
        TLV_STRUCT => {
            let raw_name = r.read_str()?;
            let cnt = r.read_u32()?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                fields.push((r.read_str()?, decode_typed_val_reader(r, spec_wire)?));
            }
            Ok(TypedVal::Struct {
                name: (!raw_name.is_empty()).then_some(raw_name),
                fields,
            })
        }
        TLV_ENUM => {
            let variant = r.read_str()?;
            let cnt = r.read_u32()?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                fields.push(decode_typed_val_reader(r, spec_wire)?);
            }
            Ok(TypedVal::Enum { variant, fields })
        }
        t => Err(crate::wasm::runtime::RuntimeError::Wasmtime(format!(
            "unknown TypedVal TLV tag {t}"
        ))),
    }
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

pub(crate) fn validate_component(
    bytes: &[u8],
    label: &str,
) -> Result<(), crate::wasm::host_config::RuntimeError> {
    wasmparser::Validator::new_with_features(wasmparser::WasmFeatures::all())
        .validate_all(bytes)
        .map_err(|e| crate::wasm::host_config::RuntimeError::Wasmtime(format!("{label}: {e}")))?;
    Ok(())
}

fn push_comp_type_tag(w: &mut crate::wasm::tlv::TlvWriter, ty: &crate::ir::Type) {
    use crate::ir::Type;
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

fn call_component_cli(
    export: &str,
    req: &[u8],
    label: &str,
) -> Result<Vec<u8>, crate::wasm::host_config::RuntimeError> {
    let comp = crate::wasm::bridge::call_cli_framed_default(
        export,
        &[crate::wasm::WasmArg::Bytes(req)],
        2_000_000_000,
    )
    .map_err(crate::wasm::host_config::RuntimeError::Wasmtime)?;
    validate_component(&comp, label)?;
    Ok(comp)
}

/// Wraps a validated Terrane Core Wasm binary (`core_wasm`) and its `module_ir` into a
/// standards-compliant, `wasmparser`-validated WebAssembly Component Model binary.
pub fn emit_component(
    core_wasm: &[u8],
    module_ir: &crate::ir::Module,
) -> Result<Vec<u8>, crate::wasm::host_config::RuntimeError> {
    let val_structs = classify_value_structs(module_ir);
    let mut w = crate::wasm::tlv::TlvWriter::with_capacity(core_wasm.len() + 256);
    w.push_u32_bytes(core_wasm);
    w.push_u32(module_ir.structs.len());
    for st in &module_ir.structs {
        w.push_u32_str(&st.name);
        w.push_u8(u8::from(val_structs.contains(st.name.as_str())));
        w.push_u32(st.fields.len());
        for f in &st.fields {
            w.push_u32_str(&f.name);
            push_comp_type_tag(&mut w, &f.ty);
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
                push_comp_type_tag(&mut w, fty);
            }
        }
    }
    w.push_u32(module_ir.functions.len());
    for f in &module_ir.functions {
        w.push_u32_str(&f.name);
        w.push_u32(f.params.len());
        for p in &f.params {
            w.push_u32_str(&p.name);
            push_comp_type_tag(&mut w, &p.ty);
        }
        push_comp_type_tag(&mut w, &f.ret);
    }
    call_component_cli("component_emit", &w.into_vec(), "invalid component binary")
}

/// Composes `consumer` with one or more named `providers` into a single standalone,
/// `wasmparser`-validated WebAssembly Component binary.
pub fn compose_components(
    consumer: &[u8],
    providers: &[(&str, &[u8])],
) -> Result<Vec<u8>, crate::wasm::host_config::RuntimeError> {
    validate_component(consumer, "invalid input component")?;
    let mut cap = 8 + consumer.len();
    for &(alias, bytes) in providers {
        validate_component(bytes, "invalid input component")?;
        cap += 8 + alias.len() + bytes.len();
    }
    let mut w = crate::wasm::tlv::TlvWriter::with_capacity(cap);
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
