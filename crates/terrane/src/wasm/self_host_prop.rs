//! Canonical self-hosted `TypedVal` TLV encoder and decoder shared between Stage-0 Rust
//! (`wasm.exec` protocol v2) and Terrane's self-hosted scenario runners (`cli/verify/scenarios`).

use crate::wasm::runtime::RuntimeError;
use crate::wasm::tlv::{TlvReader, u32_len};
use crate::wasm::typed_val::TypedVal;

const TAG_INT: u8 = 1;
const TAG_BOOL: u8 = 2;
const TAG_UNIT: u8 = 3;
const TAG_BYTES: u8 = 4;
const TAG_BUF: u8 = 5;
const TAG_STRUCT: u8 = 6;
const TAG_ENUM: u8 = 7;

fn push_len_str(out: &mut Vec<u8>, s: &str) -> Result<(), RuntimeError> {
    out.extend_from_slice(&u32_len(s.len(), "tlv_str")?.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

/// Appends a [`TypedVal`] in canonical self-hosted TLV format.
pub fn encode_typed_val_tlv(val: &TypedVal, out: &mut Vec<u8>) -> Result<(), RuntimeError> {
    match val {
        TypedVal::I64(v) => {
            out.push(TAG_INT);
            out.extend_from_slice(&v.to_le_bytes());
        }
        TypedVal::I32(v) => {
            out.push(TAG_INT);
            out.extend_from_slice(&i64::from(*v).to_le_bytes());
        }
        TypedVal::Bool(b) => {
            out.push(TAG_BOOL);
            out.push(u8::from(*b));
        }
        TypedVal::Unit => out.push(TAG_UNIT),
        TypedVal::Bytes(b) => {
            out.push(TAG_BYTES);
            out.extend_from_slice(&u32_len(b.len(), "bytes_tlv")?.to_le_bytes());
            out.extend_from_slice(b);
        }
        TypedVal::Buf(b) => {
            out.push(TAG_BUF);
            out.extend_from_slice(&u32_len(b.len(), "buf_tlv")?.to_le_bytes());
            for v in b {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        TypedVal::Struct { name, fields } => {
            out.push(TAG_STRUCT);
            push_len_str(out, name.as_deref().unwrap_or(""))?;
            out.extend_from_slice(&u32_len(fields.len(), "struct_tlv")?.to_le_bytes());
            for (k, v) in fields {
                push_len_str(out, k)?;
                encode_typed_val_tlv(v, out)?;
            }
        }
        TypedVal::Enum { variant, fields } => {
            out.push(TAG_ENUM);
            push_len_str(out, variant)?;
            out.extend_from_slice(&u32_len(fields.len(), "enum_tlv")?.to_le_bytes());
            for v in fields {
                encode_typed_val_tlv(v, out)?;
            }
        }
    }
    Ok(())
}

fn decode_typed_val_reader(r: &mut TlvReader<'_>) -> Result<TypedVal, RuntimeError> {
    match r.read_u8()? {
        TAG_INT => Ok(TypedVal::I64(r.read_i64()?)),
        TAG_BOOL => Ok(TypedVal::Bool(r.read_u8()? != 0)),
        TAG_UNIT => Ok(TypedVal::Unit),
        TAG_BYTES => Ok(TypedVal::Bytes(r.read_bytes()?)),
        TAG_BUF => {
            let cnt = r.read_u32()?;
            let mut out = Vec::with_capacity(cnt.min(r.remaining() / 8));
            for _ in 0..cnt {
                out.push(r.read_i64()?);
            }
            Ok(TypedVal::Buf(out))
        }
        TAG_STRUCT => {
            let raw_name = r.read_str()?;
            let cnt = r.read_u32()?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                let k = r.read_str()?;
                let v = decode_typed_val_reader(r)?;
                fields.push((k, v));
            }
            Ok(TypedVal::Struct {
                name: (!raw_name.is_empty()).then_some(raw_name),
                fields,
            })
        }
        TAG_ENUM => {
            let variant = r.read_str()?;
            let cnt = r.read_u32()?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                fields.push(decode_typed_val_reader(r)?);
            }
            Ok(TypedVal::Enum { variant, fields })
        }
        t => Err(RuntimeError::Wasmtime(format!(
            "unknown TypedVal TLV tag {t}"
        ))),
    }
}

/// Decodes a [`TypedVal`] from canonical self-hosted TLV bytes at `*pos`.
pub fn decode_typed_val_tlv(data: &[u8], pos: &mut usize) -> Result<TypedVal, RuntimeError> {
    let slice = data
        .get(*pos..)
        .ok_or_else(|| RuntimeError::Wasmtime("TypedVal TLV offset out of bounds".to_owned()))?;
    let mut r = TlvReader::new(slice, "TypedVal");
    let val = decode_typed_val_reader(&mut r)?;
    *pos += r.pos();
    Ok(val)
}
