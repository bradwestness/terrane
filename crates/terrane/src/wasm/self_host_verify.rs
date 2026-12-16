//! Host bridge for `spec_verify.wasm` property & fuzzing passes
//! (`parse_property_heading`, `split_property_bullet`, `generate_fuzz_batch`).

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

/// Decoded `#### Fuzz (...)` / `#### Property (...)` heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHostPropertyHeader {
    /// Run count (`0..=100_000`).
    pub seeds: u32,
    /// Declared variable generators.
    pub vars: Vec<FuzzVar>,
    /// `true` for `Property (...)`, `false` for `Fuzz (...)`.
    pub is_property_heading: bool,
}

/// Decoded top-level relational split from `spec_verify.wasm::split_property_bullet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelfHostBulletSplit {
    /// Relational operator tag (`1=Eq, 2=Ne, 3=Lt, 4=Le, 5=Gt, 6=Ge`).
    pub op_tag: u8,
    /// LHS byte range start.
    pub lhs_start: usize,
    /// LHS byte range end.
    pub lhs_end: usize,
    /// RHS byte range start.
    pub rhs_start: usize,
    /// RHS byte range end.
    pub rhs_end: usize,
}

fn decode_fuzz_var(r: &mut TlvReader<'_>) -> Result<FuzzVar, RuntimeError> {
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

/// Parses a `Fuzz (...)` or `Property (...)` heading via `spec_verify.wasm::parse_property_heading`.
pub fn parse_property_heading_self_hosted(
    heading: &str,
    int_consts: &[(&str, i64)],
) -> Result<Result<SelfHostPropertyHeader, String>, RuntimeError> {
    let mut w = TlvWriter::with_capacity(4 + int_consts.len() * 16);
    w.push_int_consts(int_consts);
    let consts_tlv = w.into_vec();
    let raw = call_wasm_bytes(
        &active_seed(PASS_SPEC_VERIFY),
        "parse_property_heading",
        &[],
        &[heading.as_bytes(), &consts_tlv],
        &[],
    )?;
    let rest = match split_status_frame("parse_property_heading", &raw, 0, 1)? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(rest, "parse_property_heading");
    let is_property_heading = r.read_u8()? != 0;
    let seeds = u32::try_from(r.read_u32()?)
        .map_err(|_| RuntimeError::Wasmtime("parse_property_heading seeds overflow".to_owned()))?;
    let vcnt = r.read_u32()?;
    let mut vars = Vec::with_capacity(vcnt);
    for _ in 0..vcnt {
        vars.push(decode_fuzz_var(&mut r)?);
    }
    Ok(Ok(SelfHostPropertyHeader {
        seeds,
        vars,
        is_property_heading,
    }))
}

/// Splits a `Fuzz` / `Property` bullet on its top-level relational operator via `spec_verify.wasm`.
pub fn split_property_bullet_self_hosted(
    bullet: &str,
) -> Result<Result<SelfHostBulletSplit, String>, RuntimeError> {
    let raw = call_wasm_bytes(
        &active_seed(PASS_SPEC_VERIFY),
        "split_property_bullet",
        &[],
        &[bullet.as_bytes()],
        &[],
    )?;
    let rest = match split_status_frame("split_property_bullet", &raw, 0, 1)? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(rest, "split_property_bullet");
    let split = SelfHostBulletSplit {
        op_tag: r.read_u8()?,
        lhs_start: r.read_u32()?,
        lhs_end: r.read_u32()?,
        rhs_start: r.read_u32()?,
        rhs_end: r.read_u32()?,
    };
    r.expect_eof()?;
    Ok(Ok(split))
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
