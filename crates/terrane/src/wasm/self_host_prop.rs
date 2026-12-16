//! Host bridges for self-hosted `.trn.v.md` constant/case/substitution helpers, Mermaid
//! topology & FSM verification planners (`plate_linker.wasm`), and resumable algebraic
//! property evaluation (`orchestrator.wasm`).

use crate::wasm::bridge::{OutputKind, run_wasm_with_bytes, run_wasm_with_raw_bufs};
use crate::wasm::runtime::RuntimeError;
use crate::wasm::seed_override::{PASS_ORCHESTRATOR, PASS_PLATE_LINKER, active_seed};
use crate::wasm::tlv::{
    TlvReader, TlvWriter, call_wasm_bytes, pass_cfg, split_status_frame, u32_len,
};
use crate::wasm::typed_val::TypedVal;

const TAG_INT: u8 = 1;
const TAG_BOOL: u8 = 2;
const TAG_UNIT: u8 = 3;
const TAG_BYTES: u8 = 4;
const TAG_BUF: u8 = 5;
const TAG_STRUCT: u8 = 6;
const TAG_ENUM: u8 = 7;

/// Parsed `### Case` bullet target returned by `plate_linker.wasm::parse_case_bullet`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelfHostCaseTarget {
    /// `- seed: <u64>`
    Seed,
    /// `- returns:` / `- result:`
    Returns,
    /// `- stdout:`
    Stdout,
    /// Parameter by 0-based index.
    Param(usize),
}

/// Validated FSM return-mode plan returned by `plate_linker.wasm::plan_fsm_verification`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfHostFsmRetMode {
    /// Function returns an integer state tag (`< 0` for forbidden transitions).
    IntCode,
    /// Function returns the state enum directly (stays in `from` for forbidden transitions).
    DirectState,
    /// Function returns a tagged result enum with an accepted variant carrying the state payload.
    TaggedResult {
        /// Accepted variant name.
        accepted: String,
        /// Optional explicit rejected variant name.
        rejected: Option<String>,
    },
}

/// Complete validated Mermaid `stateDiagram-v2` verification plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelfHostFsmPlan {
    /// Index of the state enum in `module.enums`.
    pub state_enum_idx: usize,
    /// Index of the event enum in `module.enums`.
    pub event_enum_idx: usize,
    /// Resolved return-value convention.
    pub ret_mode: SelfHostFsmRetMode,
    /// Flattened `|States| * |Events|` expected target state indices (`None` = forbidden transition).
    pub expected_to: Vec<Option<usize>>,
}

/// Outcome of one step of `orchestrator.wasm::eval_prop_step`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelfHostPropStep {
    /// Evaluation finished with a final [`TypedVal`].
    Done(TypedVal),
    /// Evaluation requires the host to invoke Wasm function `callee(args...)` and append its result.
    NeedCall {
        /// Exported function name.
        callee: String,
        /// Evaluated arguments.
        args: Vec<TypedVal>,
    },
    /// Evaluation failed with a structured error message.
    Error(String),
}

/// Validates a `.trn.v.md` `## Constants` name via `plate_linker.wasm::validate_const_name`.
/// Returns `0` (valid), `1` (invalid identifier), or `2` (reserved keyword).
pub fn validate_const_name_self_hosted(name: &str) -> Result<i64, RuntimeError> {
    Ok(run_wasm_with_bytes(
        &active_seed(PASS_PLATE_LINKER),
        "validate_const_name",
        name.as_bytes(),
        &[],
        OutputKind::Scalar,
        &pass_cfg(),
    )?
    .return_i64)
}

/// Parses a `### Case` bullet via `plate_linker.wasm::parse_case_bullet`.
pub fn parse_case_bullet_self_hosted(
    bullet: &str,
    param_names: &[&str],
) -> Result<Result<(SelfHostCaseTarget, String), String>, RuntimeError> {
    let joined = param_names.join("\n");
    let raw = call_wasm_bytes(
        &active_seed(PASS_PLATE_LINKER),
        "parse_case_bullet",
        &[],
        &[bullet.as_bytes(), joined.as_bytes()],
        &[],
    )?;
    let rest = match split_status_frame("parse_case_bullet", &raw, 1, 0)? {
        Ok(p) => p,
        Err(msg) => return Ok(Err(msg)),
    };
    let mut r = TlvReader::new(rest, "parse_case_bullet");
    let kind = r.read_u8()?;
    let idx = r.read_u16()?;
    let target = match kind {
        0 => SelfHostCaseTarget::Seed,
        1 => SelfHostCaseTarget::Returns,
        2 => SelfHostCaseTarget::Stdout,
        3 => SelfHostCaseTarget::Param(idx),
        t => {
            return Err(RuntimeError::Wasmtime(format!(
                "parse_case_bullet bad target tag {t}"
            )));
        }
    };
    let val = String::from_utf8(r.rest().to_vec())
        .map_err(|e| RuntimeError::Wasmtime(format!("parse_case_bullet UTF-8: {e}")))?;
    Ok(Ok((target, val)))
}

/// Performs capture-avoiding `## Constants` substitution on a canonical S-expression string
/// via `plate_linker.wasm::substitute_sexpr_consts`.
pub fn substitute_sexpr_consts_self_hosted(
    expr_src: &str,
    consts: &[(&str, String)],
    shadowed: &[&str],
) -> Result<String, RuntimeError> {
    let mut cw = TlvWriter::with_capacity(consts.len() * 24);
    for (k, v) in consts {
        cw.push_u32_str(k);
        cw.push_u32_str(v);
    }
    let mut sw = TlvWriter::with_capacity(shadowed.len() * 12);
    for s in shadowed {
        sw.push_u32_str(s);
    }
    let ctlv = cw.into_vec();
    let stlv = sw.into_vec();
    let raw = call_wasm_bytes(
        &active_seed(PASS_PLATE_LINKER),
        "substitute_sexpr_consts",
        &[],
        &[expr_src.as_bytes(), &ctlv, &stlv],
        &[],
    )?;
    String::from_utf8(raw)
        .map_err(|e| RuntimeError::Wasmtime(format!("substitute_sexpr_consts UTF-8: {e}")))
}

/// Verifies a closed-world Mermaid `flowchart` (`## Topology`) via `plate_linker.wasm::verify_topology_edges`.
pub fn verify_topology_edges_self_hosted(input: &[u8]) -> Result<Vec<String>, RuntimeError> {
    let raw = call_wasm_bytes(
        &active_seed(PASS_PLATE_LINKER),
        "verify_topology_edges",
        &[],
        &[input],
        &[],
    )?;
    TlvReader::new(&raw, "verify_topology_edges").read_str_list()
}

/// Validates and builds a Mermaid `stateDiagram-v2` verification plan via `plate_linker.wasm::plan_fsm_verification`.
pub fn plan_fsm_verification_self_hosted(
    input: &[u8],
) -> Result<Result<SelfHostFsmPlan, Vec<String>>, RuntimeError> {
    let raw = call_wasm_bytes(
        &active_seed(PASS_PLATE_LINKER),
        "plan_fsm_verification",
        &[],
        &[input],
        &[],
    )?;
    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "plan_fsm_verification empty output".to_owned(),
        ));
    };
    let mut r = TlvReader::new(rest, "plan_fsm_verification");
    if tag == 0 {
        return Ok(Err(r.read_str_list()?));
    }
    if tag != 1 {
        return Err(RuntimeError::Wasmtime(format!(
            "plan_fsm_verification bad status {tag}"
        )));
    }
    let state_enum_idx = r.read_u32()?;
    let event_enum_idx = r.read_u32()?;
    let rmode = r.read_u8()?;
    let acc = r.read_str()?;
    let has_rej = r.read_u8()?;
    let rej = r.read_str()?;
    let ret_mode = match rmode {
        0 => SelfHostFsmRetMode::IntCode,
        1 => SelfHostFsmRetMode::DirectState,
        2 => SelfHostFsmRetMode::TaggedResult {
            accepted: acc,
            rejected: (has_rej != 0).then_some(rej),
        },
        m => {
            return Err(RuntimeError::Wasmtime(format!(
                "fsm_plan unknown ret mode {m}"
            )));
        }
    };
    let cell_cnt = r.read_u32()?;
    let mut expected_to = Vec::with_capacity(cell_cnt);
    for _ in 0..cell_cnt {
        let raw_v = r.read_u32()?;
        let signed = i32::from_le_bytes(
            u32::try_from(raw_v)
                .map_err(|_| RuntimeError::Wasmtime("fsm_plan cell overflow".to_owned()))?
                .to_le_bytes(),
        );
        expected_to.push(usize::try_from(signed).ok());
    }
    Ok(Ok(SelfHostFsmPlan {
        state_enum_idx,
        event_enum_idx,
        ret_mode,
        expected_to,
    }))
}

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

/// Runs one resumable step of `orchestrator.wasm::eval_prop_step`.
pub fn eval_prop_step_self_hosted(
    expr_src: &str,
    env_tlv: &[u8],
    cache_tlv: &[u8],
    meta_tlv: &[u8],
) -> Result<SelfHostPropStep, RuntimeError> {
    let raw = call_wasm_bytes(
        &active_seed(PASS_ORCHESTRATOR),
        "eval_prop_step",
        &[],
        &[expr_src.as_bytes(), env_tlv, cache_tlv, meta_tlv],
        &[],
    )?;
    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "eval_prop_step empty output".to_owned(),
        ));
    };
    let mut r = TlvReader::new(rest, "eval_prop_step");
    match tag {
        0 => Ok(SelfHostPropStep::Error(
            String::from_utf8_lossy(rest).into_owned(),
        )),
        1 => Ok(SelfHostPropStep::Done(decode_typed_val_reader(&mut r)?)),
        2 => {
            let callee = r.read_str()?;
            let nargs = r.read_u32()?;
            let mut args = Vec::with_capacity(nargs.min(16));
            for _ in 0..nargs {
                args.push(decode_typed_val_reader(&mut r)?);
            }
            Ok(SelfHostPropStep::NeedCall { callee, args })
        }
        t => Err(RuntimeError::Wasmtime(format!(
            "eval_prop_step bad status tag {t}"
        ))),
    }
}

/// Compares two canonical `TypedVal` TLV values under `op_code` (`0=Eq..5=Ge`) via
/// `orchestrator.wasm::compare_prop_vals`.
pub fn compare_prop_vals_self_hosted(
    op_code: i64,
    lhs_tlv: &[u8],
    rhs_tlv: &[u8],
    meta_tlv: &[u8],
) -> Result<bool, RuntimeError> {
    let res = run_wasm_with_raw_bufs(
        &active_seed(PASS_ORCHESTRATOR),
        "compare_prop_vals",
        &[op_code],
        &[
            (lhs_tlv, u32_len(lhs_tlv.len(), "lhs_tlv")?),
            (rhs_tlv, u32_len(rhs_tlv.len(), "rhs_tlv")?),
            (meta_tlv, u32_len(meta_tlv.len(), "meta_tlv")?),
        ],
        &[],
        OutputKind::Scalar,
        &pass_cfg(),
    )?;
    Ok(res.return_i64 != 0)
}
