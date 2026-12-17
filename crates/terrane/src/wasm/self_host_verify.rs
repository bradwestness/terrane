//! Input domain generator descriptors (`FuzzGen`, `FuzzVar`) decoded from `spec_verify.wasm`
//! property headings. Batch generation executes inside `cli.wasm::run_algebraic_property`.

use crate::wasm::runtime::RuntimeError;
use crate::wasm::tlv::TlvReader;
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
