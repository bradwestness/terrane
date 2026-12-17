//! Host bridge for `spec_verify.wasm` fuzz batch generation (`generate_fuzz_batch`).

use crate::wasm::runtime::RuntimeError;
use crate::wasm::seed_override::{PASS_SPEC_VERIFY, active_seed};
use crate::wasm::tlv::{TlvReader, TlvWriter, call_wasm_bytes, split_status_frame};
use crate::wasm::typed_val::TypedVal;
use serde::{Deserialize, Serialize};

/// Input domain generator for a structured `### Fuzz` or `### Property` variable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FuzzGen {
    /// Signed integer in inclusive range `[lo, hi]`.
    IntRange {
        /// Inclusive lower bound.
        lo: i64,
        /// Inclusive upper bound.
        hi: i64,
    },
    /// Arbitrary `bytes` slice with length in `[min_len, max_len]` (edge corpus + mutations).
    Bytes {
        /// Minimum byte length.
        min_len: usize,
        /// Maximum byte length.
        max_len: usize,
    },
    /// Printable ASCII `bytes` (`0x20..=0x7E`) with length in `[min_len, max_len]`.
    Ascii {
        /// Minimum byte length.
        min_len: usize,
        /// Maximum byte length.
        max_len: usize,
    },
    /// `buf` (`i64` slice) with length in `[min_len, max_len]` and elements in `[elem_lo, elem_hi]`.
    Buf {
        /// Minimum element count.
        min_len: usize,
        /// Maximum element count.
        max_len: usize,
        /// Inclusive minimum element value.
        elem_lo: i64,
        /// Inclusive maximum element value.
        elem_hi: i64,
    },
}

/// Named fuzz/property generator binding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FuzzVar {
    /// Quantified variable name.
    pub name: String,
    /// Input generator domain.
    pub generator: FuzzGen,
}

/// Back-compat alias for [`FuzzGen`].
pub type SelfHostFuzzGen = FuzzGen;

/// Back-compat alias for [`FuzzVar`].
pub type SelfHostFuzzVar = FuzzVar;

pub(crate) fn decode_fuzz_var(r: &mut TlvReader<'_>) -> Result<FuzzVar, RuntimeError> {
    let name = r.read_u16_str()?;
    let generator = match r.read_u8()? {
        1 => FuzzGen::IntRange {
            lo: r.read_i64()?,
            hi: r.read_i64()?,
        },
        2 => FuzzGen::Bytes {
            min_len: r.read_u32()?,
            max_len: r.read_u32()?,
        },
        3 => FuzzGen::Ascii {
            min_len: r.read_u32()?,
            max_len: r.read_u32()?,
        },
        4 => FuzzGen::Buf {
            min_len: r.read_u32()?,
            max_len: r.read_u32()?,
            elem_lo: r.read_i64()?,
            elem_hi: r.read_i64()?,
        },
        other => {
            return Err(RuntimeError::Wasmtime(format!(
                "spec_verify::parse_property_heading unknown kind {other}"
            )));
        }
    };
    Ok(FuzzVar { name, generator })
}

fn encode_fuzz_gens(gens: &[FuzzGen]) -> Vec<u8> {
    let mut w = TlvWriter::with_capacity(4 + gens.len() * 25);
    w.push_u32(gens.len());
    for g in gens {
        match *g {
            FuzzGen::IntRange { lo, hi } => {
                w.push_u8(1);
                w.push_i64(lo);
                w.push_i64(hi);
            }
            FuzzGen::Bytes { min_len, max_len } => {
                w.push_u8(2);
                w.push_u32(min_len);
                w.push_u32(max_len);
            }
            FuzzGen::Ascii { min_len, max_len } => {
                w.push_u8(3);
                w.push_u32(min_len);
                w.push_u32(max_len);
            }
            FuzzGen::Buf {
                min_len,
                max_len,
                elem_lo,
                elem_hi,
            } => {
                w.push_u8(4);
                w.push_u32(min_len);
                w.push_u32(max_len);
                w.push_i64(elem_lo);
                w.push_i64(elem_hi);
            }
        }
    }
    w.into_vec()
}

fn decode_fuzz_val(r: &mut TlvReader<'_>) -> Result<TypedVal, RuntimeError> {
    match r.read_u8()? {
        1 => Ok(TypedVal::I64(r.read_i64()?)),
        2 => Ok(TypedVal::Bytes(r.read_bytes()?)),
        3 => {
            let blen = r.read_u32()?;
            let mut elems = Vec::with_capacity(blen);
            for _ in 0..blen {
                elems.push(r.read_i64()?);
            }
            Ok(TypedVal::Buf(elems))
        }
        other => Err(RuntimeError::Wasmtime(format!(
            "generate_fuzz_batch bad value tag {other}"
        ))),
    }
}

/// Generates `seeds` deterministic typed fuzz input tuples via `spec_verify.wasm::generate_fuzz_batch`.
pub fn generate_fuzz_batch_self_hosted(
    gens: &[FuzzGen],
    seeds: u32,
    base_seed: u64,
) -> Result<Vec<Vec<TypedVal>>, RuntimeError> {
    let vars_tlv = encode_fuzz_gens(gens);
    let seed_i64 = i64::from_ne_bytes(base_seed.to_ne_bytes());
    let raw = call_wasm_bytes(
        &active_seed(PASS_SPEC_VERIFY),
        "generate_fuzz_batch",
        &[],
        &[&vars_tlv],
        &[i64::from(seeds), seed_i64],
    )?;
    let rest = split_status_frame("generate_fuzz_batch", &raw, 0, 1)?
        .map_err(|msg| RuntimeError::Wasmtime(format!("generate_fuzz_batch error: {msg}")))?;
    let mut r = TlvReader::new(rest, "generate_fuzz_batch");
    let run_count = r.read_u32()?;
    let mut runs = Vec::with_capacity(run_count);
    for _ in 0..run_count {
        let mut row = Vec::with_capacity(gens.len());
        for _ in 0..gens.len() {
            row.push(decode_fuzz_val(&mut r)?);
        }
        runs.push(row);
    }
    Ok(runs)
}
