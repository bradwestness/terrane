//! Host bridge for the Stage 3A self-hosted Executable Markdown spec parser
//! (`compiler/spec_parser.trn` -> `spec_parser.wasm`).

use crate::bridge::{OutputKind, run_wasm_with_bytes};
use crate::runtime::{RunConfig, RuntimeError};
use serde::{Deserialize, Serialize};

const HEADER_LEN: usize = 16;
const RECORD_STRIDE: usize = 6;

const REC_EXPORT: i64 = 1;
const REC_PARAM: i64 = 2;
const REC_CONTRACT: i64 = 3;
const REC_DEP: i64 = 4;
const REC_CONST: i64 = 5;
const REC_INCLUDE: i64 = 6;
const REC_MERMAID_EDGE: i64 = 11;
const REC_MERMAID_TO: i64 = 12;

/// Parsed parameter from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecParam {
    /// Parameter name.
    pub name: String,
    /// Parameter type token as written in `.trnspec.md`.
    pub ty: String,
}

/// Parsed export signature from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecExport {
    /// Exported function name.
    pub name: String,
    /// Declared parameters in order.
    pub params: Vec<SelfHostSpecParam>,
    /// Return type token as written in `.trnspec.md`.
    pub ret: String,
    /// Number of `Given`/`Requires` contracts.
    pub requires_count: usize,
    /// Number of `Returns`/`Ensures` contracts.
    pub ensures_count: usize,
}

/// Parsed `## Dependencies` entry from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecDep {
    /// Target plate namespace.
    pub plate: String,
    /// Optional `blake3:` hex prefix.
    pub hash: Option<String>,
    /// Optional capability allow bitmask (`None` if unconstrained).
    pub allow_mask: Option<u8>,
}

/// Parsed Mermaid `stateDiagram-v2` transition from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostMermaidTransition {
    /// Source state variant.
    pub from: String,
    /// Target state variant.
    pub to: String,
    /// Event label text.
    pub event: String,
}

/// Complete structured parse output returned by `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecOutput {
    /// Top-level `# <namespace>` title.
    pub name: String,
    /// Whether `Only:` or `Allow:` was declared.
    pub has_allowlist: bool,
    /// Allowed capability bitmask (`1=alloc, 2=io, 4=clock, 8=rng, 16=net, 32=fs`).
    pub allow_mask: u8,
    /// Denied capability bitmask (`1=alloc, 2=io, 4=clock, 8=rng, 16=net, 32=fs`).
    pub deny_mask: u8,
    /// Optional `Wasm size` limit in bytes.
    pub max_wasm_bytes: Option<usize>,
    /// Optional `Memory` / `Arena` limit in bytes.
    pub max_arena_bytes: Option<u32>,
    /// Optional `Fuel` limit.
    pub max_fuel: Option<u64>,
    /// Declared `## Dependencies`.
    pub deps: Vec<SelfHostSpecDep>,
    /// Declared `## Includes` (for `_plate.trnspec.md` manifests).
    pub includes: Vec<String>,
    /// Declared `## Constants` names.
    pub constants: Vec<String>,
    /// Exported function signatures and contract counts.
    pub exports: Vec<SelfHostSpecExport>,
    /// Total executable scenarios (table rows, cases, state machines, simulate, fuzz).
    pub scenario_count: usize,
    /// Total contract bullets (`Given` + `Returns`).
    pub contract_count: usize,
    /// Parsed Mermaid `stateDiagram-v2` transitions.
    pub mermaid_transitions: Vec<SelfHostMermaidTransition>,
    /// Raw 16-word header emitted by `compiler/spec_parser.wasm` (for chaining into `plate_linker.wasm`).
    pub header_words: Vec<i64>,
    /// Exact Wasm instruction fuel consumed.
    pub fuel_consumed: u64,
    /// Arena bytes used by the self-hosted parser.
    pub arena_bytes_used: u32,
}

/// Parse error reported by `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecError {
    /// Numeric error code (`1..=16`).
    pub code: i64,
    /// 1-based line number where parsing failed.
    pub line: usize,
}

/// Runs the compiled `compiler/spec_parser.wasm` module on `src` and decodes its flat AST buffer.
pub fn parse_markdown_spec_with_wasm(
    spec_parser_wasm: &[u8],
    src: &str,
) -> Result<Result<SelfHostSpecOutput, SelfHostSpecError>, RuntimeError> {
    let cfg = RunConfig {
        fuel_limit: 5_000_000,
        ..RunConfig::default()
    };
    let run = run_wasm_with_bytes(
        spec_parser_wasm,
        "parse_spec_md",
        src.as_bytes(),
        &[],
        OutputKind::I64Buf,
        &cfg,
    )?;
    let words = run
        .output_i64s
        .ok_or_else(|| RuntimeError::Wasmtime("spec_parser returned no i64 buffer".to_owned()))?;
    if words.len() < HEADER_LEN {
        return Err(RuntimeError::Wasmtime(format!(
            "spec_parser returned truncated header ({} words)",
            words.len()
        )));
    }
    let status = words[0];
    if status != 0 {
        let line = usize::try_from(words[1]).unwrap_or(1);
        return Ok(Err(SelfHostSpecError { code: status, line }));
    }

    let name = slice_str(src, words[2], words[3])?;
    let cap_flags = u64::try_from(words[4]).unwrap_or(0);
    let has_allowlist = (cap_flags & 1) != 0;
    let allow_mask = u8::try_from((cap_flags >> 1) & 0x3F).unwrap_or(0);
    let deny_mask = u8::try_from((cap_flags >> 7) & 0x3F).unwrap_or(0);
    let max_wasm_bytes = (words[5] >= 0).then(|| usize::try_from(words[5]).unwrap_or(0));
    let max_arena_bytes = (words[6] >= 0).then(|| u32::try_from(words[6]).unwrap_or(0));
    let max_fuel = (words[7] >= 0).then(|| u64::try_from(words[7]).unwrap_or(0));
    let rec_count = usize::try_from(words[8]).unwrap_or(0);
    let scenario_count = usize::try_from(words[12]).unwrap_or(0);
    let contract_count = usize::try_from(words[14]).unwrap_or(0);

    let decoded = decode_records(src, &words, rec_count)?;

    Ok(Ok(SelfHostSpecOutput {
        name,
        has_allowlist,
        allow_mask,
        deny_mask,
        max_wasm_bytes,
        max_arena_bytes,
        max_fuel,
        deps: decoded.deps,
        includes: decoded.includes,
        constants: decoded.constants,
        exports: decoded.exports,
        scenario_count,
        contract_count,
        mermaid_transitions: decoded.mermaid_transitions,
        header_words: words[..HEADER_LEN].to_vec(),
        fuel_consumed: run.fuel_consumed,
        arena_bytes_used: run.arena_bytes_used,
    }))
}

struct DecodedRecords {
    deps: Vec<SelfHostSpecDep>,
    includes: Vec<String>,
    constants: Vec<String>,
    exports: Vec<SelfHostSpecExport>,
    mermaid_transitions: Vec<SelfHostMermaidTransition>,
}

fn decode_records(
    src: &str,
    words: &[i64],
    rec_count: usize,
) -> Result<DecodedRecords, RuntimeError> {
    let mut deps = Vec::new();
    let mut includes = Vec::new();
    let mut constants = Vec::new();
    let mut exports: Vec<SelfHostSpecExport> = Vec::new();
    let mut pending_params: Vec<SelfHostSpecParam> = Vec::new();
    let mut mermaid_transitions = Vec::new();
    let mut pending_mm_from: Option<String> = None;

    for idx in 0..rec_count {
        let base = HEADER_LEN + idx * RECORD_STRIDE;
        if base + RECORD_STRIDE > words.len() {
            break;
        }
        let (kind, w1, w2, w3, w4, w5) = (
            words[base],
            words[base + 1],
            words[base + 2],
            words[base + 3],
            words[base + 4],
            words[base + 5],
        );
        match kind {
            REC_PARAM => {
                pending_params.push(SelfHostSpecParam {
                    name: slice_str(src, w2, w3)?,
                    ty: slice_str(src, w4, w5)?,
                });
            }
            REC_EXPORT => {
                exports.push(SelfHostSpecExport {
                    name: slice_str(src, w1, w2)?,
                    params: std::mem::take(&mut pending_params),
                    ret: slice_str(src, w3, w4)?,
                    requires_count: 0,
                    ensures_count: 0,
                });
            }
            REC_CONTRACT => {
                if let Ok(ei) = usize::try_from(w1)
                    && let Some(exp) = exports.get_mut(ei)
                {
                    if w2 == 0 {
                        exp.requires_count += 1;
                    } else {
                        exp.ensures_count += 1;
                    }
                }
            }
            REC_DEP => {
                let plate = slice_str(src, w1, w2)?;
                let hash = if w4 > w3 {
                    Some(slice_str(src, w3, w4)?)
                } else {
                    None
                };
                let allow_mask = if w5 >= 0 { u8::try_from(w5).ok() } else { None };
                deps.push(SelfHostSpecDep {
                    plate,
                    hash,
                    allow_mask,
                });
            }
            REC_CONST => constants.push(slice_str(src, w1, w2)?),
            REC_INCLUDE => includes.push(slice_str(src, w1, w2)?),
            REC_MERMAID_EDGE if w2 == 2 => {
                pending_mm_from = Some(slice_str(src, w3, w4)?);
            }
            REC_MERMAID_TO => {
                if let Some(from) = pending_mm_from.take() {
                    mermaid_transitions.push(SelfHostMermaidTransition {
                        from,
                        to: slice_str(src, w2, w3)?,
                        event: slice_str(src, w4, w5)?,
                    });
                }
            }
            _ => {}
        }
    }

    Ok(DecodedRecords {
        deps,
        includes,
        constants,
        exports,
        mermaid_transitions,
    })
}

fn slice_str(src: &str, s: i64, e: i64) -> Result<String, RuntimeError> {
    let start = usize::try_from(s)
        .map_err(|_| RuntimeError::Wasmtime(format!("negative span start {s}")))?;
    let end =
        usize::try_from(e).map_err(|_| RuntimeError::Wasmtime(format!("negative span end {e}")))?;
    let slice = src
        .get(start..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("invalid UTF-8 span {start}..{end}")))?;
    Ok(slice.to_owned())
}
