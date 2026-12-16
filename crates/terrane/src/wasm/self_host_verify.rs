//! Host bridge for `spec_verify.wasm` property & fuzzing passes
//! (`parse_property_heading`, `split_property_bullet`, `generate_fuzz_batch`).

use crate::wasm::bootstrap::BOOTSTRAP_SPEC_VERIFY_WASM;
use crate::wasm::bridge::{OutputKind, run_wasm_with_raw_bufs};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::typed_val::TypedVal;

/// Decoded variable generator from `spec_verify.wasm::parse_property_heading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfHostFuzzGen {
    /// Closed signed 64-bit integer range `[lo, hi]`.
    IntRange {
        /// Inclusive lower bound.
        lo: i64,
        /// Inclusive upper bound.
        hi: i64,
    },
    /// Arbitrary byte slice of length `[min_len, max_len]`.
    Bytes {
        /// Minimum slice length.
        min_len: usize,
        /// Maximum slice length.
        max_len: usize,
    },
    /// Printable ASCII byte slice of length `[min_len, max_len]`.
    Ascii {
        /// Minimum slice length.
        min_len: usize,
        /// Maximum slice length.
        max_len: usize,
    },
    /// `i64` buffer of length `[min_len, max_len]` with elements in `[elem_lo, elem_hi]`.
    Buf {
        /// Minimum buffer length.
        min_len: usize,
        /// Maximum buffer length.
        max_len: usize,
        /// Inclusive minimum element value.
        elem_lo: i64,
        /// Inclusive maximum element value.
        elem_hi: i64,
    },
}

/// Decoded variable binding from `spec_verify.wasm::parse_property_heading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHostFuzzVar {
    /// Bound variable name.
    pub name: String,
    /// Generator kind and bounds.
    pub generator: SelfHostFuzzGen,
}

/// Decoded `#### Fuzz (...)` / `#### Property (...)` heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHostPropertyHeader {
    /// Run count (`0..=100_000`).
    pub seeds: u32,
    /// Declared variable generators.
    pub vars: Vec<SelfHostFuzzVar>,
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

fn verify_cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    }
}

pub(crate) fn read_u16(data: &[u8], pos: &mut usize, ctx: &str) -> Result<usize, RuntimeError> {
    let end = pos
        .checked_add(2)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: u16 offset overflow")))?;
    let s = data
        .get(*pos..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: truncated u16")))?;
    *pos = end;
    Ok(u16::from_le_bytes([s[0], s[1]]) as usize)
}

pub(crate) fn read_u32(data: &[u8], pos: &mut usize, ctx: &str) -> Result<usize, RuntimeError> {
    let end = pos
        .checked_add(4)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: u32 offset overflow")))?;
    let s = data
        .get(*pos..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: truncated u32")))?;
    *pos = end;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize)
}

pub(crate) fn read_i64(data: &[u8], pos: &mut usize, ctx: &str) -> Result<i64, RuntimeError> {
    let end = pos
        .checked_add(8)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: i64 offset overflow")))?;
    let s = data
        .get(*pos..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: truncated i64")))?;
    *pos = end;
    Ok(i64::from_le_bytes([
        s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
    ]))
}

fn decode_fuzz_var(rest: &[u8], pos: &mut usize) -> Result<SelfHostFuzzVar, RuntimeError> {
    let nlen = read_u16(rest, pos, "parse_property_heading")?;
    let nend = pos
        .checked_add(nlen)
        .ok_or_else(|| RuntimeError::Wasmtime("parse_property_heading name overflow".to_owned()))?;
    let name = std::str::from_utf8(rest.get(*pos..nend).ok_or_else(|| {
        RuntimeError::Wasmtime("parse_property_heading truncated name".to_owned())
    })?)
    .map_err(|e| RuntimeError::Wasmtime(format!("parse_property_heading bad name UTF-8: {e}")))?
    .to_owned();
    *pos = nend;
    let kind = *rest.get(*pos).ok_or_else(|| {
        RuntimeError::Wasmtime("parse_property_heading truncated kind".to_owned())
    })?;
    *pos += 1;
    let generator = match kind {
        1 => SelfHostFuzzGen::IntRange {
            lo: read_i64(rest, pos, "parse_property_heading")?,
            hi: read_i64(rest, pos, "parse_property_heading")?,
        },
        2 => SelfHostFuzzGen::Bytes {
            min_len: read_u32(rest, pos, "parse_property_heading")?,
            max_len: read_u32(rest, pos, "parse_property_heading")?,
        },
        3 => SelfHostFuzzGen::Ascii {
            min_len: read_u32(rest, pos, "parse_property_heading")?,
            max_len: read_u32(rest, pos, "parse_property_heading")?,
        },
        4 => SelfHostFuzzGen::Buf {
            min_len: read_u32(rest, pos, "parse_property_heading")?,
            max_len: read_u32(rest, pos, "parse_property_heading")?,
            elem_lo: read_i64(rest, pos, "parse_property_heading")?,
            elem_hi: read_i64(rest, pos, "parse_property_heading")?,
        },
        other => {
            return Err(RuntimeError::Wasmtime(format!(
                "spec_verify::parse_property_heading unknown kind {other}"
            )));
        }
    };
    Ok(SelfHostFuzzVar { name, generator })
}

/// Parses a `Fuzz (...)` or `Property (...)` heading via `spec_verify.wasm::parse_property_heading`.
pub fn parse_property_heading_self_hosted(
    heading: &str,
    int_consts: &[(&str, i64)],
) -> Result<Result<SelfHostPropertyHeader, String>, RuntimeError> {
    let mut consts_tlv = Vec::with_capacity(4 + int_consts.len() * 16);
    let cnt_u32 = u32::try_from(int_consts.len())
        .map_err(|_| RuntimeError::Wasmtime("too many integer constants".to_owned()))?;
    consts_tlv.extend_from_slice(&cnt_u32.to_le_bytes());
    for (name, val) in int_consts {
        let nlen = u16::try_from(name.len())
            .map_err(|_| RuntimeError::Wasmtime("const name > u16".to_owned()))?;
        consts_tlv.extend_from_slice(&nlen.to_le_bytes());
        consts_tlv.extend_from_slice(name.as_bytes());
        consts_tlv.extend_from_slice(&val.to_le_bytes());
    }
    let h_len = u32::try_from(heading.len())
        .map_err(|_| RuntimeError::Wasmtime("heading > u32".to_owned()))?;
    let c_len = u32::try_from(consts_tlv.len())
        .map_err(|_| RuntimeError::Wasmtime("consts_tlv > u32".to_owned()))?;
    let raw = run_wasm_with_raw_bufs(
        BOOTSTRAP_SPEC_VERIFY_WASM,
        "parse_property_heading",
        &[],
        &[(heading.as_bytes(), h_len), (&consts_tlv, c_len)],
        &[],
        OutputKind::Bytes,
        &verify_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime("spec_verify::parse_property_heading returned no bytes".to_owned())
    })?;

    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "spec_verify::parse_property_heading empty output".to_owned(),
        ));
    };
    if tag == 1 {
        let msg = String::from_utf8(rest.to_vec()).map_err(|e| {
            RuntimeError::Wasmtime(format!(
                "spec_verify::parse_property_heading bad UTF-8: {e}"
            ))
        })?;
        return Ok(Err(msg));
    }
    if tag != 0 || rest.len() < 9 {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_verify::parse_property_heading bad status {tag}"
        )));
    }
    let is_property_heading = rest[0] != 0;
    let mut pos = 1usize;
    let seeds = u32::try_from(read_u32(rest, &mut pos, "parse_property_heading")?)
        .map_err(|_| RuntimeError::Wasmtime("parse_property_heading seeds overflow".to_owned()))?;
    let vcnt = read_u32(rest, &mut pos, "parse_property_heading")?;
    let mut vars = Vec::with_capacity(vcnt);
    for _ in 0..vcnt {
        vars.push(decode_fuzz_var(rest, &mut pos)?);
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
    let blen = u32::try_from(bullet.len())
        .map_err(|_| RuntimeError::Wasmtime("bullet > u32".to_owned()))?;
    let raw = run_wasm_with_raw_bufs(
        BOOTSTRAP_SPEC_VERIFY_WASM,
        "split_property_bullet",
        &[],
        &[(bullet.as_bytes(), blen)],
        &[],
        OutputKind::Bytes,
        &verify_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime("spec_verify::split_property_bullet returned no bytes".to_owned())
    })?;

    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "spec_verify::split_property_bullet empty output".to_owned(),
        ));
    };
    if tag == 1 {
        let msg = String::from_utf8(rest.to_vec()).map_err(|e| {
            RuntimeError::Wasmtime(format!("spec_verify::split_property_bullet bad UTF-8: {e}"))
        })?;
        return Ok(Err(msg));
    }
    if tag != 0 || rest.len() != 17 {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_verify::split_property_bullet bad payload len={}",
            rest.len()
        )));
    }
    let op_tag = rest[0];
    let mut pos = 1usize;
    Ok(Ok(SelfHostBulletSplit {
        op_tag,
        lhs_start: read_u32(rest, &mut pos, "split_property_bullet")?,
        lhs_end: read_u32(rest, &mut pos, "split_property_bullet")?,
        rhs_start: read_u32(rest, &mut pos, "split_property_bullet")?,
        rhs_end: read_u32(rest, &mut pos, "split_property_bullet")?,
    }))
}

fn encode_fuzz_gens(gens: &[SelfHostFuzzGen]) -> Result<Vec<u8>, RuntimeError> {
    let mut out = Vec::with_capacity(4 + gens.len() * 25);
    let vcnt = u32::try_from(gens.len())
        .map_err(|_| RuntimeError::Wasmtime("too many fuzz vars".to_owned()))?;
    out.extend_from_slice(&vcnt.to_le_bytes());
    for g in gens {
        match *g {
            SelfHostFuzzGen::IntRange { lo, hi } => {
                out.push(1);
                out.extend_from_slice(&lo.to_le_bytes());
                out.extend_from_slice(&hi.to_le_bytes());
            }
            SelfHostFuzzGen::Bytes { min_len, max_len }
            | SelfHostFuzzGen::Ascii { min_len, max_len } => {
                out.push(if matches!(g, SelfHostFuzzGen::Bytes { .. }) {
                    2
                } else {
                    3
                });
                out.extend_from_slice(
                    &u32::try_from(min_len)
                        .map_err(|_| RuntimeError::Wasmtime("min_len > u32".to_owned()))?
                        .to_le_bytes(),
                );
                out.extend_from_slice(
                    &u32::try_from(max_len)
                        .map_err(|_| RuntimeError::Wasmtime("max_len > u32".to_owned()))?
                        .to_le_bytes(),
                );
            }
            SelfHostFuzzGen::Buf {
                min_len,
                max_len,
                elem_lo,
                elem_hi,
            } => {
                out.push(4);
                out.extend_from_slice(
                    &u32::try_from(min_len)
                        .map_err(|_| RuntimeError::Wasmtime("min_len > u32".to_owned()))?
                        .to_le_bytes(),
                );
                out.extend_from_slice(
                    &u32::try_from(max_len)
                        .map_err(|_| RuntimeError::Wasmtime("max_len > u32".to_owned()))?
                        .to_le_bytes(),
                );
                out.extend_from_slice(&elem_lo.to_le_bytes());
                out.extend_from_slice(&elem_hi.to_le_bytes());
            }
        }
    }
    Ok(out)
}

fn decode_fuzz_val(rest: &[u8], pos: &mut usize) -> Result<TypedVal, RuntimeError> {
    let vtag = *rest.get(*pos).ok_or_else(|| {
        RuntimeError::Wasmtime("generate_fuzz_batch truncated val tag".to_owned())
    })?;
    *pos += 1;
    match vtag {
        1 => Ok(TypedVal::I64(read_i64(rest, pos, "generate_fuzz_batch")?)),
        2 => {
            let blen = read_u32(rest, pos, "generate_fuzz_batch")?;
            let bend = pos.checked_add(blen).ok_or_else(|| {
                RuntimeError::Wasmtime("generate_fuzz_batch bytes overflow".to_owned())
            })?;
            let slice = rest.get(*pos..bend).ok_or_else(|| {
                RuntimeError::Wasmtime("generate_fuzz_batch truncated bytes".to_owned())
            })?;
            *pos = bend;
            Ok(TypedVal::Bytes(slice.to_vec()))
        }
        3 => {
            let blen = read_u32(rest, pos, "generate_fuzz_batch")?;
            let mut elems = Vec::with_capacity(blen);
            for _ in 0..blen {
                elems.push(read_i64(rest, pos, "generate_fuzz_batch")?);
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
    gens: &[SelfHostFuzzGen],
    seeds: u32,
    base_seed: u64,
) -> Result<Vec<Vec<TypedVal>>, RuntimeError> {
    let vars_tlv = encode_fuzz_gens(gens)?;
    let vlen = u32::try_from(vars_tlv.len())
        .map_err(|_| RuntimeError::Wasmtime("vars_tlv > u32".to_owned()))?;
    let seed_i64 = i64::from_ne_bytes(base_seed.to_ne_bytes());
    let raw = run_wasm_with_raw_bufs(
        BOOTSTRAP_SPEC_VERIFY_WASM,
        "generate_fuzz_batch",
        &[],
        &[(&vars_tlv, vlen)],
        &[i64::from(seeds), seed_i64],
        OutputKind::Bytes,
        &verify_cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime("spec_verify::generate_fuzz_batch returned no bytes".to_owned())
    })?;

    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "spec_verify::generate_fuzz_batch empty output".to_owned(),
        ));
    };
    if tag == 1 {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_verify::generate_fuzz_batch error: {}",
            String::from_utf8_lossy(rest)
        )));
    }
    if tag != 0 {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_verify::generate_fuzz_batch bad status {tag}"
        )));
    }
    let mut pos = 0usize;
    let run_count = read_u32(rest, &mut pos, "generate_fuzz_batch")?;
    let mut runs = Vec::with_capacity(run_count);
    for _ in 0..run_count {
        let mut row = Vec::with_capacity(gens.len());
        for _ in 0..gens.len() {
            row.push(decode_fuzz_val(rest, &mut pos)?);
        }
        runs.push(row);
    }
    Ok(runs)
}
