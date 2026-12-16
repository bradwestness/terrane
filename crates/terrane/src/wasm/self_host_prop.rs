//! Host bridges for self-hosted `.trn.md` constant/case/substitution helpers, Mermaid
//! topology & FSM verification planners (`plate_linker.wasm`), and resumable algebraic
//! property evaluation (`orchestrator.wasm`).

use crate::wasm::bootstrap::{BOOTSTRAP_ORCHESTRATOR_WASM, BOOTSTRAP_PLATE_LINKER_WASM};
use crate::wasm::bridge::{OutputKind, run_wasm_with_bytes, run_wasm_with_raw_bufs};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::self_host_verify::{read_i64, read_u32};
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

fn cfg() -> RunConfig {
    RunConfig {
        fuel_limit: 50_000_000,
        ..RunConfig::default()
    }
}

fn u32_len(len: usize, ctx: &str) -> Result<u32, RuntimeError> {
    u32::try_from(len).map_err(|_| RuntimeError::Wasmtime(format!("{ctx}: length exceeds u32")))
}

fn push_len_str(out: &mut Vec<u8>, s: &str) -> Result<(), RuntimeError> {
    let l = u32_len(s.len(), "tlv_str")?;
    out.extend_from_slice(&l.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

fn read_str(data: &[u8], pos: &mut usize, ctx: &str) -> Result<String, RuntimeError> {
    let len = read_u32(data, pos, ctx)?;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: string offset overflow")))?;
    let slice = data
        .get(*pos..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("{ctx}: truncated string")))?;
    *pos = end;
    String::from_utf8(slice.to_vec())
        .map_err(|e| RuntimeError::Wasmtime(format!("{ctx}: invalid UTF-8: {e}")))
}

fn decode_len_msgs(data: &[u8], pos: &mut usize, ctx: &str) -> Result<Vec<String>, RuntimeError> {
    let cnt = read_u32(data, pos, ctx)?;
    let mut out = Vec::with_capacity(cnt.min(64));
    for _ in 0..cnt {
        out.push(read_str(data, pos, ctx)?);
    }
    Ok(out)
}

/// Validates a `.trn.md` `## Constants` name via `plate_linker.wasm::validate_const_name`.
/// Returns `0` (valid), `1` (invalid identifier), or `2` (reserved keyword).
pub fn validate_const_name_self_hosted(name: &str) -> Result<i64, RuntimeError> {
    Ok(run_wasm_with_bytes(
        BOOTSTRAP_PLATE_LINKER_WASM,
        "validate_const_name",
        name.as_bytes(),
        &[],
        OutputKind::Scalar,
        &cfg(),
    )?
    .return_i64)
}

/// Parses a `### Case` bullet via `plate_linker.wasm::parse_case_bullet`.
pub fn parse_case_bullet_self_hosted(
    bullet: &str,
    param_names: &[&str],
) -> Result<Result<(SelfHostCaseTarget, String), String>, RuntimeError> {
    let joined = param_names.join("\n");
    let raw = run_wasm_with_raw_bufs(
        BOOTSTRAP_PLATE_LINKER_WASM,
        "parse_case_bullet",
        &[],
        &[
            (bullet.as_bytes(), u32_len(bullet.len(), "bullet")?),
            (joined.as_bytes(), u32_len(joined.len(), "params")?),
        ],
        &[],
        OutputKind::Bytes,
        &cfg(),
    )?
    .output_bytes
    .ok_or_else(|| RuntimeError::Wasmtime("parse_case_bullet returned no bytes".to_owned()))?;
    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "parse_case_bullet empty output".to_owned(),
        ));
    };
    if tag == 0 {
        return Ok(Err(String::from_utf8_lossy(rest).into_owned()));
    }
    if tag != 1 || rest.len() < 3 {
        return Err(RuntimeError::Wasmtime(
            "parse_case_bullet malformed output".to_owned(),
        ));
    }
    let idx = usize::from(u16::from_le_bytes([rest[1], rest[2]]));
    let target = match rest[0] {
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
    let val = String::from_utf8(rest[3..].to_vec())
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
    let mut ctlv = Vec::new();
    for (k, v) in consts {
        push_len_str(&mut ctlv, k)?;
        push_len_str(&mut ctlv, v)?;
    }
    let mut stlv = Vec::new();
    for s in shadowed {
        push_len_str(&mut stlv, s)?;
    }
    let raw = run_wasm_with_raw_bufs(
        BOOTSTRAP_PLATE_LINKER_WASM,
        "substitute_sexpr_consts",
        &[],
        &[
            (expr_src.as_bytes(), u32_len(expr_src.len(), "expr_src")?),
            (&ctlv, u32_len(ctlv.len(), "consts_tlv")?),
            (&stlv, u32_len(stlv.len(), "shadowed_tlv")?),
        ],
        &[],
        OutputKind::Bytes,
        &cfg(),
    )?
    .output_bytes
    .ok_or_else(|| {
        RuntimeError::Wasmtime("substitute_sexpr_consts returned no bytes".to_owned())
    })?;
    String::from_utf8(raw)
        .map_err(|e| RuntimeError::Wasmtime(format!("substitute_sexpr_consts UTF-8: {e}")))
}

/// Verifies a closed-world Mermaid `flowchart` (`## Topology`) via `plate_linker.wasm::verify_topology_edges`.
pub fn verify_topology_edges_self_hosted(input: &[u8]) -> Result<Vec<String>, RuntimeError> {
    let raw = run_wasm_with_bytes(
        BOOTSTRAP_PLATE_LINKER_WASM,
        "verify_topology_edges",
        input,
        &[],
        OutputKind::Bytes,
        &cfg(),
    )?
    .output_bytes
    .ok_or_else(|| RuntimeError::Wasmtime("verify_topology_edges returned no bytes".to_owned()))?;
    let mut pos = 0usize;
    decode_len_msgs(&raw, &mut pos, "verify_topology_edges")
}

/// Validates and builds a Mermaid `stateDiagram-v2` verification plan via `plate_linker.wasm::plan_fsm_verification`.
pub fn plan_fsm_verification_self_hosted(
    input: &[u8],
) -> Result<Result<SelfHostFsmPlan, Vec<String>>, RuntimeError> {
    let raw = run_wasm_with_bytes(
        BOOTSTRAP_PLATE_LINKER_WASM,
        "plan_fsm_verification",
        input,
        &[],
        OutputKind::Bytes,
        &cfg(),
    )?
    .output_bytes
    .ok_or_else(|| RuntimeError::Wasmtime("plan_fsm_verification returned no bytes".to_owned()))?;
    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "plan_fsm_verification empty output".to_owned(),
        ));
    };
    let mut pos = 0usize;
    if tag == 0 {
        return Ok(Err(decode_len_msgs(
            rest,
            &mut pos,
            "plan_fsm_verification",
        )?));
    }
    if tag != 1 {
        return Err(RuntimeError::Wasmtime(format!(
            "plan_fsm_verification bad status {tag}"
        )));
    }
    let state_enum_idx = read_u32(rest, &mut pos, "fsm_plan")?;
    let event_enum_idx = read_u32(rest, &mut pos, "fsm_plan")?;
    let rmode = *rest
        .get(pos)
        .ok_or_else(|| RuntimeError::Wasmtime("fsm_plan truncated rmode".to_owned()))?;
    pos += 1;
    let acc = read_str(rest, &mut pos, "fsm_plan")?;
    let has_rej = *rest
        .get(pos)
        .ok_or_else(|| RuntimeError::Wasmtime("fsm_plan truncated has_rej".to_owned()))?;
    pos += 1;
    let rej = read_str(rest, &mut pos, "fsm_plan")?;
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
    let cell_cnt = read_u32(rest, &mut pos, "fsm_plan")?;
    let mut expected_to = Vec::with_capacity(cell_cnt);
    for _ in 0..cell_cnt {
        let raw_v = read_u32(rest, &mut pos, "fsm_plan")?;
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

/// Decodes a [`TypedVal`] from canonical self-hosted TLV bytes at `*pos`.
pub fn decode_typed_val_tlv(data: &[u8], pos: &mut usize) -> Result<TypedVal, RuntimeError> {
    let tag = *data
        .get(*pos)
        .ok_or_else(|| RuntimeError::Wasmtime("truncated TypedVal TLV tag".to_owned()))?;
    *pos += 1;
    match tag {
        TAG_INT => Ok(TypedVal::I64(read_i64(data, pos, "TypedVal::I64")?)),
        TAG_BOOL => {
            let b = *data
                .get(*pos)
                .ok_or_else(|| RuntimeError::Wasmtime("truncated TypedVal::Bool".to_owned()))?;
            *pos += 1;
            Ok(TypedVal::Bool(b != 0))
        }
        TAG_UNIT => Ok(TypedVal::Unit),
        TAG_BYTES => {
            let len = read_u32(data, pos, "TypedVal::Bytes")?;
            let end = pos.checked_add(len).ok_or_else(|| {
                RuntimeError::Wasmtime("TypedVal::Bytes offset overflow".to_owned())
            })?;
            let slice = data
                .get(*pos..end)
                .ok_or_else(|| RuntimeError::Wasmtime("truncated TypedVal::Bytes".to_owned()))?;
            *pos = end;
            Ok(TypedVal::Bytes(slice.to_vec()))
        }
        TAG_BUF => {
            let cnt = read_u32(data, pos, "TypedVal::Buf")?;
            let mut out = Vec::with_capacity(cnt.min(data.len().saturating_sub(*pos) / 8));
            for _ in 0..cnt {
                out.push(read_i64(data, pos, "TypedVal::Buf elem")?);
            }
            Ok(TypedVal::Buf(out))
        }
        TAG_STRUCT => {
            let raw_name = read_str(data, pos, "TypedVal::Struct name")?;
            let cnt = read_u32(data, pos, "TypedVal::Struct fields")?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                let k = read_str(data, pos, "TypedVal::Struct field")?;
                let v = decode_typed_val_tlv(data, pos)?;
                fields.push((k, v));
            }
            Ok(TypedVal::Struct {
                name: (!raw_name.is_empty()).then_some(raw_name),
                fields,
            })
        }
        TAG_ENUM => {
            let variant = read_str(data, pos, "TypedVal::Enum variant")?;
            let cnt = read_u32(data, pos, "TypedVal::Enum fields")?;
            let mut fields = Vec::with_capacity(cnt.min(64));
            for _ in 0..cnt {
                fields.push(decode_typed_val_tlv(data, pos)?);
            }
            Ok(TypedVal::Enum { variant, fields })
        }
        t => Err(RuntimeError::Wasmtime(format!(
            "unknown TypedVal TLV tag {t}"
        ))),
    }
}

/// Runs one resumable step of `orchestrator.wasm::eval_prop_step`.
pub fn eval_prop_step_self_hosted(
    expr_src: &str,
    env_tlv: &[u8],
    cache_tlv: &[u8],
    meta_tlv: &[u8],
) -> Result<SelfHostPropStep, RuntimeError> {
    let raw = run_wasm_with_raw_bufs(
        BOOTSTRAP_ORCHESTRATOR_WASM,
        "eval_prop_step",
        &[],
        &[
            (expr_src.as_bytes(), u32_len(expr_src.len(), "expr_src")?),
            (env_tlv, u32_len(env_tlv.len(), "env_tlv")?),
            (cache_tlv, u32_len(cache_tlv.len(), "cache_tlv")?),
            (meta_tlv, u32_len(meta_tlv.len(), "meta_tlv")?),
        ],
        &[],
        OutputKind::Bytes,
        &cfg(),
    )?
    .output_bytes
    .ok_or_else(|| RuntimeError::Wasmtime("eval_prop_step returned no bytes".to_owned()))?;
    let Some((&tag, rest)) = raw.split_first() else {
        return Err(RuntimeError::Wasmtime(
            "eval_prop_step empty output".to_owned(),
        ));
    };
    let mut pos = 0usize;
    match tag {
        0 => Ok(SelfHostPropStep::Error(
            String::from_utf8_lossy(rest).into_owned(),
        )),
        1 => Ok(SelfHostPropStep::Done(decode_typed_val_tlv(
            rest, &mut pos,
        )?)),
        2 => {
            let callee = read_str(rest, &mut pos, "eval_prop_step callee")?;
            let nargs = read_u32(rest, &mut pos, "eval_prop_step nargs")?;
            let mut args = Vec::with_capacity(nargs.min(16));
            for _ in 0..nargs {
                args.push(decode_typed_val_tlv(rest, &mut pos)?);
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
        BOOTSTRAP_ORCHESTRATOR_WASM,
        "compare_prop_vals",
        &[op_code],
        &[
            (lhs_tlv, u32_len(lhs_tlv.len(), "lhs_tlv")?),
            (rhs_tlv, u32_len(rhs_tlv.len(), "rhs_tlv")?),
            (meta_tlv, u32_len(meta_tlv.len(), "meta_tlv")?),
        ],
        &[],
        OutputKind::Scalar,
        &cfg(),
    )?;
    Ok(res.return_i64 != 0)
}
