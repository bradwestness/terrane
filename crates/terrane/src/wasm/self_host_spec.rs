//! Host bridge for the Stage 3A self-hosted Executable Markdown spec parser
//! (`compiler/spec_parser.trn` -> `spec_parser.wasm`).

use crate::wasm::bridge::{OutputKind, run_wasm_with_bytes};
use crate::wasm::runtime::{RunConfig, RuntimeError};
use crate::wasm::self_host_smt::SmtMode;
use crate::wasm::self_host_spec_decode::decode_records;
use serde::{Deserialize, Serialize};

pub(crate) const HEADER_LEN: usize = 16;
pub(crate) const RECORD_STRIDE: usize = 6;

/// Parsed parameter from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecParam {
    /// Parameter name.
    pub name: String,
    /// Parameter type token as written in `.trn.v.md`.
    pub ty: String,
}

/// Parsed export signature from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecExport {
    /// Exported function name.
    pub name: String,
    /// Declared parameters in order.
    pub params: Vec<SelfHostSpecParam>,
    /// Return type token as written in `.trn.v.md`.
    pub ret: String,
    /// Number of `Given`/`Requires` contracts.
    pub requires_count: usize,
    /// Number of `Returns`/`Ensures` contracts.
    pub ensures_count: usize,
    /// Optional Markdown prose docstring captured under this export.
    pub doc: Option<String>,
    /// Initial states (`[*] --> S`) parsed from this export's `stateDiagram-v2` block.
    pub mermaid_initial_states: Vec<String>,
    /// Terminal states (`S --> [*]`) parsed from this export's `stateDiagram-v2` block.
    pub mermaid_terminal_states: Vec<String>,
    /// State transitions (`From --> To : Event`) parsed from this export's `stateDiagram-v2` block.
    pub mermaid_transitions: Vec<SelfHostMermaidTransition>,
}

/// Parsed `## Entrypoint` directive from `compiler/spec_parser.wasm` (`<module>` or `<module>::<fn>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostEntrypoint {
    /// Target module namespace (e.g. `main` or `app/main`).
    pub module: String,
    /// Target exported function name (defaults to `main` when omitted in `_plate.trn.v.md`).
    pub function: String,
}

/// Parsed `## Dependencies` entry from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecDep {
    /// Target plate namespace.
    pub plate: String,
    /// Optional `blake3:` hex prefix.
    pub hash: Option<String>,
    /// Optional capability allow bitmask (`None` if unconstrained).
    pub allow_mask: Option<u16>,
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

/// Parsed Mermaid `flowchart` edge from `## Topology` in `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostTopologyEdge {
    /// Resolved source namespace or node identifier.
    pub from: String,
    /// Resolved target namespace or node identifier.
    pub to: String,
    /// Optional 16-bit capability bitmask from `|...|` edge label (`None` if unlabeled).
    pub allow_mask: Option<u16>,
}

/// Parsed Mermaid `sequenceDiagram` call/response step from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSequenceStep {
    /// Exported callee function name.
    pub callee: String,
    /// Raw argument text inside `callee(...)`.
    pub args_raw: String,
    /// Optional expected return expression text + 1-based line number (`None` for `_`/`any`).
    pub expected_return_raw: Option<(String, usize)>,
    /// Optional `Note ...: stdout` expression text + 1-based line number.
    pub expected_stdout_raw: Option<(String, usize)>,
    /// 1-based line number of the call line.
    pub line_no: usize,
}

/// Parsed Mermaid `sequenceDiagram` scenario from `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSequenceScenario {
    /// Optional heading label (e.g. `Sequence: call and stdout trace`).
    pub label: Option<String>,
    /// Optional raw `- Seed: <val>` text + 1-based line number.
    pub seed_raw: Option<(String, usize)>,
    /// Ordered call/response steps.
    pub steps: Vec<SelfHostSequenceStep>,
}

/// Typed body record emitted in document order by `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SelfHostSpecRecord {
    /// `## Constants` entry (`name = value`).
    Const {
        /// Constant identifier.
        name: String,
        /// Raw value expression slice.
        value: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `## Invariants` entry (`TypeName: expr`).
    Invariant {
        /// Struct type name.
        type_name: String,
        /// Raw invariant expression slice.
        expr: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `Given`, `Returns`, or `Param` bullet under an export.
    Contract {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw bullet text (without leading `- `).
        bullet: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `#### Examples` Markdown table header row.
    ExampleHeader {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw pipe-delimited header row.
        row: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `#### Examples` Markdown table data row.
    ExampleRow {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw pipe-delimited data row.
        row: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `#### Case` block start.
    CaseStart {
        /// Enclosing export index.
        exp_idx: usize,
        /// Optional case label (after `Case:` / `Case `).
        label: Option<String>,
        /// 1-based source line number.
        line: usize,
    },
    /// Bullet inside `#### Case`.
    CaseBullet {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw bullet text (without leading `- `).
        bullet: String,
        /// 1-based source line number.
        line: usize,
    },
    /// Fenced code payload closed inside `#### Case`.
    CaseFence {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw byte slice between opening and closing fence lines.
        raw_body: String,
        /// 1-based source line number of the closing fence.
        line: usize,
    },
    /// `#### State Machine` subsection start.
    StateMachineStart {
        /// Enclosing export index.
        exp_idx: usize,
        /// 1-based source line number.
        line: usize,
    },
    /// Metadata bullet inside `#### State Machine`.
    StateMachineBullet {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw bullet text (without leading `- `).
        bullet: String,
        /// 1-based source line number.
        line: usize,
    },
    /// Valid `stateDiagram-v2` fence closed inside `#### State Machine`.
    StateMachineFence {
        /// Enclosing export index.
        exp_idx: usize,
    },
    /// `#### Simulate (...)` heading.
    SimulateHeader {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw subsection heading text.
        heading: String,
        /// 1-based source line number.
        line: usize,
    },
    /// Rule bullet under `#### Simulate`.
    SimulateBullet {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw bullet text (without leading `- `).
        bullet: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `#### Fuzz (...)` or `#### Property (...)` heading.
    FuzzHeader {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw subsection heading text.
        heading: String,
        /// 1-based source line number.
        line: usize,
    },
    /// Rule bullet under `#### Fuzz` / `#### Property`.
    FuzzBullet {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw bullet text (without leading `- `).
        bullet: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `## Topology` section marker.
    TopologyStart,
    /// `## Expect Failure` directive (`Stage:` or `Contains:`).
    ExpectFailure {
        /// `false` for `Stage:`, `true` for `Contains:`.
        is_contains: bool,
        /// Unquoted directive value.
        value: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `## Tests` section marker (identifies a test suite spec).
    TestsSection,
    /// `## Routes` entry (`METHOD /path -> handler`).
    Route {
        /// Uppercase HTTP method (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`).
        method: String,
        /// Route path pattern starting with `/` (e.g. `/orders/:id`).
        path: String,
        /// Target exported handler function name.
        handler: String,
    },
    /// `## Interface` section marker (identifies a spec-only interface contract).
    InterfaceSection,
    /// `## Bindings` entry (`iface = target`).
    Binding {
        /// Interface namespace being bound (e.g. `payments/gateway`).
        iface: String,
        /// Concrete implementation namespace (e.g. `payments/stub_gateway`).
        target: String,
        /// 1-based source line number.
        line: usize,
    },
    /// `#### Scenario: <label>` block start.
    ScenarioStart {
        /// Enclosing export index.
        exp_idx: usize,
        /// Optional human-readable scenario label.
        label: Option<String>,
        /// 1-based source line number.
        line: usize,
    },
    /// Bullet inside `#### Scenario:`.
    ScenarioBullet {
        /// Enclosing export index.
        exp_idx: usize,
        /// Raw bullet text (without leading `- `).
        bullet: String,
        /// 1-based source line number.
        line: usize,
    },
}

/// Complete structured parse output returned by `compiler/spec_parser.wasm`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelfHostSpecOutput {
    /// Top-level `# <namespace>` title.
    pub name: String,
    /// Optional module-level Markdown prose docstring.
    pub doc: Option<String>,
    /// Whether `Only:` or `Allow:` was declared.
    pub has_allowlist: bool,
    /// Allowed capability bitmask (`1=alloc, 2=io, 4=clock, 8=rng, 16=async, 32=fs, 64=http, 128=db, 256=net`).
    pub allow_mask: u16,
    /// Denied capability bitmask (`1=alloc, 2=io, 4=clock, 8=rng, 16=async, 32=fs, 64=http, 128=db, 256=net`).
    pub deny_mask: u16,
    /// Optional `Wasm size` limit in bytes.
    pub max_wasm_bytes: Option<usize>,
    /// Optional `Memory` / `Arena` limit in bytes.
    pub max_arena_bytes: Option<u32>,
    /// Optional `Fuel` limit.
    pub max_fuel: Option<u64>,
    /// Arithmetic SMT proof mode declared in `## Limits` (`int`, `checked`, or `bv64`).
    pub smt_mode: SmtMode,
    /// Whether `- Overflow:` was explicitly declared in `## Limits`.
    pub smt_mode_explicit: bool,
    /// Declared `## Dependencies`.
    pub deps: Vec<SelfHostSpecDep>,
    /// Declared `## Includes` (for `_plate.trn.v.md` manifests).
    pub includes: Vec<String>,
    /// Optional explicit `## Entrypoint` (for executable `_plate.trn.v.md` manifests).
    pub entrypoint: Option<SelfHostEntrypoint>,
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
    /// Parsed `## Topology` Mermaid `flowchart` edges (with node aliases resolved).
    pub topology_edges: Vec<SelfHostTopologyEdge>,
    /// Parsed `## Sequence` / `### Sequence` Mermaid `sequenceDiagram` scenarios.
    pub sequence_scenarios: Vec<SelfHostSequenceScenario>,
    /// Ordered body records emitted by `compiler/spec_parser.wasm` for single-pass hydration.
    pub records: Vec<SelfHostSpecRecord>,
    /// Raw 16-word header emitted by `compiler/spec_parser.wasm` (for chaining into `plate_linker.wasm`).
    pub header_words: Vec<i64>,
    /// Complete flat buffer emitted by `compiler/spec_parser.wasm` (for chaining into `orchestrator.wasm`).
    pub raw_words: Vec<i64>,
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

impl SelfHostSpecError {
    /// Returns a concise human-readable description of this error code.
    #[must_use]
    pub const fn describe(&self) -> &'static str {
        match self.code {
            1 => "missing top-level '# <spec_name>' heading",
            2 => "duplicate '# <spec_name>' heading",
            3 => "invalid spec namespace",
            4 => "unclosed fenced code block '```'",
            5 => {
                "duplicate or conflicting Permissions, Limits, Dependencies, Constants, Bindings, or Behavior/Interface/Tests section"
            }
            6 => "invalid or conflicting Permissions directive",
            7 => "invalid, duplicate, or out-of-range/overflow Limits directive",
            8 => "invalid export signature or reserved parameter name 'result'",
            9 => "invalid or misplaced subsection heading",
            10 => "invalid contract bullet or unsafe @file(...) fixture path",
            11 => "invalid Examples Markdown table",
            12 => "invalid Mermaid block (stateDiagram-v2, flowchart, or sequenceDiagram)",
            13 => "invalid Constants bullet",
            14 => "invalid Dependencies, Includes, Entrypoint, or Bindings bullet",
            15 => "invalid Simulate section",
            16 => "invalid Fuzz section",
            17 => "spec record buffer capacity exceeded",
            _ => "spec parse error",
        }
    }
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
    let allow_mask = u16::try_from((cap_flags >> 1) & 0xFFFF).unwrap_or(0);
    let deny_mask = u16::try_from((cap_flags >> 17) & 0xFFFF).unwrap_or(0);
    let smt_mode = SmtMode::from_bits(cap_flags >> 33);
    let smt_mode_explicit = ((cap_flags >> 35) & 1) != 0;
    let max_wasm_bytes = (words[5] >= 0).then(|| usize::try_from(words[5]).unwrap_or(0));
    let max_arena_bytes = (words[6] >= 0).then(|| u32::try_from(words[6]).unwrap_or(0));
    let max_fuel = (words[7] >= 0).then(|| u64::try_from(words[7]).unwrap_or(0));
    let rec_count = usize::try_from(words[8]).unwrap_or(0);
    let scenario_count = usize::try_from(words[12]).unwrap_or(0);
    let contract_count = usize::try_from(words[14]).unwrap_or(0);

    let decoded = decode_records(src, &words, rec_count)?;

    Ok(Ok(SelfHostSpecOutput {
        name,
        doc: decoded.module_doc,
        has_allowlist,
        allow_mask,
        deny_mask,
        max_wasm_bytes,
        max_arena_bytes,
        max_fuel,
        smt_mode,
        smt_mode_explicit,
        deps: decoded.deps,
        includes: decoded.includes,
        entrypoint: decoded.entrypoint,
        constants: decoded.constants,
        exports: decoded.exports,
        scenario_count,
        contract_count,
        mermaid_transitions: decoded.mermaid_transitions,
        topology_edges: decoded.topology_edges,
        sequence_scenarios: decoded.sequence_scenarios,
        records: decoded.records,
        header_words: words[..HEADER_LEN].to_vec(),
        raw_words: words,
        fuel_consumed: run.fuel_consumed,
        arena_bytes_used: run.arena_bytes_used,
    }))
}

pub(crate) fn join_doc_lines(lines: &[String]) -> Option<String> {
    let start = lines.iter().position(|l| !l.trim().is_empty())?;
    let end = lines.iter().rposition(|l| !l.trim().is_empty())?;
    let mut out = String::new();
    let mut prev_blank = false;
    for (idx, l) in lines[start..=end].iter().enumerate() {
        let t = l.trim();
        if t.is_empty() {
            prev_blank = true;
        } else {
            if idx > 0 {
                out.push_str(if prev_blank { "\n\n" } else { " " });
            }
            out.push_str(t);
            prev_blank = false;
        }
    }
    if out.is_empty() { None } else { Some(out) }
}

pub(crate) fn slice_str(src: &str, s: i64, e: i64) -> Result<String, RuntimeError> {
    let start = usize::try_from(s)
        .map_err(|_| RuntimeError::Wasmtime(format!("negative span start {s}")))?;
    let end =
        usize::try_from(e).map_err(|_| RuntimeError::Wasmtime(format!("negative span end {e}")))?;
    let slice = src
        .get(start..end)
        .ok_or_else(|| RuntimeError::Wasmtime(format!("invalid UTF-8 span {start}..{end}")))?;
    Ok(slice.to_owned())
}
