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
            Self::Enum { variant, fields } => {
                if fields.is_empty() {
                    f.write_str(variant)
                } else {
                    write!(f, "{variant}(")?;
                    for (i, fld) in fields.iter().enumerate() {
                        if i > 0 {
                            f.write_str(", ")?;
                        }
                        write!(f, "{fld}")?;
                    }
                    f.write_str(")")
                }
            }
            Self::Struct { name, fields } => {
                if let Some(n) = name {
                    write!(f, "{n} ")?;
                }
                f.write_str("{ ")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                f.write_str(" }")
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
    for st in &module_ir.structs {
        for f in &st.fields {
            if let Type::Named(n) = &f.ty {
                eligible.remove(n.as_str());
            }
        }
    }
    for en in &module_ir.enums {
        for v in &en.variants {
            for ty in &v.fields {
                if let Type::Named(n) = ty {
                    eligible.remove(n.as_str());
                }
            }
        }
    }
    for f in &module_ir.functions {
        for p in &f.params {
            if p.mode == ParamMode::Mut
                && let Type::Named(n) = &p.ty
            {
                eligible.remove(n.as_str());
            }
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

fn push_len_str(out: &mut Vec<u8>, s: &str) -> Result<(), crate::wasm::runtime::RuntimeError> {
    out.extend_from_slice(&crate::wasm::tlv::u32_len(s.len(), "tlv_str")?.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

/// Appends a [`TypedVal`] in canonical self-hosted TLV format.
pub fn encode_typed_val_tlv(
    val: &TypedVal,
    out: &mut Vec<u8>,
) -> Result<(), crate::wasm::runtime::RuntimeError> {
    match val {
        TypedVal::I64(v) => {
            out.push(TLV_INT);
            out.extend_from_slice(&v.to_le_bytes());
        }
        TypedVal::I32(v) => {
            out.push(TLV_INT);
            out.extend_from_slice(&i64::from(*v).to_le_bytes());
        }
        TypedVal::Bool(b) => {
            out.push(TLV_BOOL);
            out.push(u8::from(*b));
        }
        TypedVal::Unit => out.push(TLV_UNIT),
        TypedVal::Bytes(b) => {
            out.push(TLV_BYTES);
            out.extend_from_slice(&crate::wasm::tlv::u32_len(b.len(), "bytes_tlv")?.to_le_bytes());
            out.extend_from_slice(b);
        }
        TypedVal::Buf(b) => {
            out.push(TLV_BUF);
            out.extend_from_slice(&crate::wasm::tlv::u32_len(b.len(), "buf_tlv")?.to_le_bytes());
            for v in b {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        TypedVal::Struct { name, fields } => {
            out.push(TLV_STRUCT);
            push_len_str(out, name.as_deref().unwrap_or(""))?;
            out.extend_from_slice(
                &crate::wasm::tlv::u32_len(fields.len(), "struct_tlv")?.to_le_bytes(),
            );
            for (k, v) in fields {
                push_len_str(out, k)?;
                encode_typed_val_tlv(v, out)?;
            }
        }
        TypedVal::Enum { variant, fields } => {
            out.push(TLV_ENUM);
            push_len_str(out, variant)?;
            out.extend_from_slice(
                &crate::wasm::tlv::u32_len(fields.len(), "enum_tlv")?.to_le_bytes(),
            );
            for v in fields {
                encode_typed_val_tlv(v, out)?;
            }
        }
    }
    Ok(())
}

fn decode_typed_val_reader(
    r: &mut crate::wasm::tlv::TlvReader<'_>,
) -> Result<TypedVal, crate::wasm::runtime::RuntimeError> {
    match r.read_u8()? {
        TLV_INT => Ok(TypedVal::I64(r.read_i64()?)),
        TLV_BOOL => Ok(TypedVal::Bool(r.read_u8()? != 0)),
        TLV_UNIT => Ok(TypedVal::Unit),
        TLV_BYTES => Ok(TypedVal::Bytes(r.read_bytes()?)),
        TLV_BUF => {
            let cnt = r.read_u32()?;
            let mut out = Vec::with_capacity(cnt.min(r.remaining() / 8));
            for _ in 0..cnt {
                out.push(r.read_i64()?);
            }
            Ok(TypedVal::Buf(out))
        }
        TLV_STRUCT => {
            let raw_name = r.read_str()?;
            let cnt = r.read_u32()?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                fields.push((r.read_str()?, decode_typed_val_reader(r)?));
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
                fields.push(decode_typed_val_reader(r)?);
            }
            Ok(TypedVal::Enum { variant, fields })
        }
        t => Err(crate::wasm::runtime::RuntimeError::Wasmtime(format!(
            "unknown TypedVal TLV tag {t}"
        ))),
    }
}

/// Decodes a [`TypedVal`] from canonical self-hosted TLV bytes at `*pos`.
pub fn decode_typed_val_tlv(
    data: &[u8],
    pos: &mut usize,
) -> Result<TypedVal, crate::wasm::runtime::RuntimeError> {
    let slice = data.get(*pos..).ok_or_else(|| {
        crate::wasm::runtime::RuntimeError::Wasmtime("TypedVal TLV offset out of bounds".to_owned())
    })?;
    let mut r = crate::wasm::tlv::TlvReader::new(slice, "TypedVal");
    let val = decode_typed_val_reader(&mut r)?;
    *pos += r.pos();
    Ok(val)
}
