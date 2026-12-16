//! AST definitions for Executable Markdown (`.trn.md`) boundary specifications.

use crate::ir::{Effect, SExpr, Type};
pub use crate::wasm::{FuzzGen, FuzzVar};
use crate::wasm::{SmtMode, TypedVal};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// Error returned while parsing a `.trn.md` specification document.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[error("spec parse error at {line}:{col}: {message}")]
pub struct SpecParseError {
    /// 1-based line number.
    pub line: usize,
    /// 1-based column number.
    pub col: usize,
    /// Explanation of the syntax failure.
    pub message: String,
}

/// A parsed `.trn.md` specification defining the human-audited boundary of a Terrane module.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spec {
    /// Target module/world name.
    pub name: String,
    /// Optional spec version tag (e.g. `v1`).
    pub version: String,
    /// Optional human-authored module documentation captured from preamble prose under `# <name>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Least-privilege capability allow/deny policy.
    pub capabilities: CapabilityPolicy,
    /// Capability-attenuated plate dependencies (e.g., `std (allow: alloc)`).
    #[serde(default)]
    pub deps: Vec<DepSpec>,
    /// Shared spec-level constants (`## Constants`) substituted into contracts and examples.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub constants: BTreeMap<String, TypedVal>,
    /// Module-level struct invariants (`## Invariants`) automatically assumed on matching
    /// parameters and proved on matching return values and mutated parameters.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invariants: Vec<TypeInvariant>,
    /// Exported function signatures and Z3-checked contracts.
    pub exports: Vec<ExportSpec>,
    /// Hard bare-metal Wasm/fuel/arena ceilings.
    pub budget: Budget,
    /// Executable acceptance assertions and seeded property checks.
    pub scenarios: Vec<Scenario>,
    /// `true` when the spec uses `## Tests` instead of `## Behavior`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_test_spec: bool,
    /// `true` when the spec declares a spec-only `## Interface` (no `.trn` implementation).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_interface: bool,
    /// Compile-time DI bindings (`interface -> implementation`) from `## Bindings` (and ancestors).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub bindings: BTreeMap<String, String>,
    /// Optional `## Expect Failure` contract for negative verification tests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect_failure: Option<ExpectFailure>,
    /// Declarative HTTP routes declared under `## Routes` (`METHOD /path -> handler`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<RouteSpec>,
}

/// An HTTP route binding declared under `## Routes` (`METHOD /path -> handler`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteSpec {
    /// Uppercase HTTP method (`GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `HEAD`, `OPTIONS`).
    pub method: String,
    /// Path pattern starting with `/` (may contain `:param` segments or trailing `/*`).
    pub path: String,
    /// Name of the exported handler function in `## Behavior`.
    pub handler: String,
}

/// Negative test expectation declared under `## Expect Failure` in a `.trn.md` test spec.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpectFailure {
    /// Expected failure stage (`check`, `capabilities`, `dependencies`, `proof`, `budget`, `scenario`, `export`).
    pub stage: String,
    /// Optional case-sensitive substring expected in the failure message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contains: Option<String>,
}

/// Capability allowlist and denylist enforced across every function in a module.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityPolicy {
    /// Whether an explicit `allow: [...]` clause was specified.
    pub has_allowlist: bool,
    /// Explicitly allowed capabilities.
    pub allow: BTreeSet<Effect>,
    /// Explicitly denied capabilities.
    pub deny: BTreeSet<Effect>,
}

/// A capability-attenuated plate dependency declared in `## Dependencies` / `## Plates`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepSpec {
    /// Target plate namespace (e.g., `std`, `std/core`, `std/alloc`).
    pub plate: String,
    /// Optional BLAKE3 Merkle hash pin (hex prefix >= 8 chars or full 64-char digest).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// Optional capability attenuation ceiling (`allow: ...`).
    /// Every transitively invoked function from this plate must stay within this set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allow: Option<BTreeSet<Effect>>,
}

/// A module-level struct invariant declared under `## Invariants` (`TypeName: expr`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TypeInvariant {
    /// Struct type name (e.g. `StrBuf`).
    pub type_name: String,
    /// Lowered invariant predicate referencing struct fields directly.
    pub expr: SExpr,
}

/// Typed parameter declaration in a `.trn.md` export signature.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParamSpec {
    /// Parameter name.
    pub name: String,
    /// Parameter type.
    pub ty: Type,
    /// Optional human-authored parameter description (`- Param name: ...`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
}

/// An exported function signature with spec-authoritative `requires` / `ensures` contracts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportSpec {
    /// Exported function name.
    pub name: String,
    /// Optional human-authored function documentation captured from prose under the function heading.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Parameters in declaration order.
    pub params: Vec<ParamSpec>,
    /// Return type.
    pub ret: Type,
    /// Preconditions assumed by the spec (never weaker than the spec requires).
    pub requires: Vec<SExpr>,
    /// Postconditions proved against the implementation by Z3.
    pub ensures: Vec<SExpr>,
}

/// Hard resource ceilings verified against emitted Wasm and Wasmtime execution.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    /// Maximum permitted `.wasm` binary size in bytes.
    pub max_wasm_bytes: Option<usize>,
    /// Maximum permitted linear-memory arena bytes per invocation.
    pub max_arena_bytes: Option<u32>,
    /// Maximum permitted Wasm instruction fuel per invocation.
    pub max_fuel: Option<u64>,
    /// Optional SMT arithmetic proof mode (`int`, `checked`, or `bv64`) from `- Overflow:`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smt_mode: Option<SmtMode>,
}

/// Seeded property test over an integer range `[lo, hi]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropertyScenario {
    /// Number of deterministic random samples (in addition to endpoints `lo` and `hi`).
    pub seeds: u32,
    /// Quantified integer variable name.
    pub var: String,
    /// Inclusive lower bound.
    pub lo: i64,
    /// Inclusive upper bound.
    pub hi: i64,
    /// Exported function name invoked in the property.
    pub callee: String,
    /// Argument expressions (may reference `var`).
    pub args: Vec<SExpr>,
    /// Oracle expression producing the expected `i64` return value.
    pub expected: SExpr,
}

/// Either an inline typed value or a relative fixture file loaded as `bytes`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaseValue {
    /// Inline typed value.
    Val(TypedVal),
    /// Relative path to a fixture file loaded as `TypedVal::Bytes`.
    FileBytes(String),
}

/// Rich typed call scenario from a `.trn.md` `### Examples` table or `### Case` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedCallScenario {
    /// Exported function name.
    pub callee: String,
    /// Optional human label from `### Case: <label>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Typed argument values in parameter declaration order.
    pub args: Vec<CaseValue>,
    /// Expected return value (`returns` / `result` column or field), if asserted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_return: Option<CaseValue>,
    /// Expected captured UTF-8 `stdout` (`stdout` column or field), if asserted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_stdout: Option<CaseValue>,
    /// Optional deterministic RNG/clock seed (`seed` column or field).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
}

/// A single labeled state transition `from --> to : event` from a Mermaid `stateDiagram-v2`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMachineTransition {
    /// Source state enum variant name.
    pub from: String,
    /// Triggering event enum variant name.
    pub event: String,
    /// Destination state enum variant name.
    pub to: String,
}

/// Closed-world finite state machine parsed from a ```` ```mermaid ```` `stateDiagram-v2` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMachineScenario {
    /// Exported transition function being exhaustively verified (e.g. `step_order`).
    pub callee: String,
    /// Initial state(s) declared via `[*] --> State`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub initial_states: Vec<String>,
    /// Terminal state(s) declared via `State --> [*]`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terminal_states: Vec<String>,
    /// Allowed transitions `From --> To : Event`; every omitted `(state, event)` pair must reject.
    pub transitions: Vec<StateMachineTransition>,
    /// Optional boolean predicate export checked against `terminal_states` (e.g. `is_terminal`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminal_check: Option<String>,
    /// Optional override for the accepted outcome variant name (auto-detected when unambiguous).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_variant: Option<String>,
    /// Optional override for the rejected outcome variant name (auto-detected when omitted).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rejected_variant: Option<String>,
}

/// Comparison operator for a multi-seed `### Simulate` invariant check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SimulateOp {
    /// Exact typed value equality (`==`).
    Eq,
    /// Typed value inequality (`!=`).
    Ne,
    /// Signed integer less-than (`<`).
    Lt,
    /// Signed integer less-than-or-equal (`<=`).
    Le,
    /// Signed integer greater-than (`>`).
    Gt,
    /// Signed integer greater-than-or-equal (`>=`).
    Ge,
}

impl SimulateOp {
    /// Decodes a self-hosted comparison operator tag (`1=Eq, 2=Ne, 3=Lt, 4=Le, 5=Gt, 6=Ge`).
    #[must_use]
    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            1 => Some(Self::Eq),
            2 => Some(Self::Ne),
            3 => Some(Self::Lt),
            4 => Some(Self::Le),
            5 => Some(Self::Gt),
            6 => Some(Self::Ge),
            _ => None,
        }
    }
}

/// Multi-seed deterministic chaos simulation scenario (`### Simulate (N seeds)`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimulateScenario {
    /// Exported function invoked across all seeds.
    pub callee: String,
    /// Number of sequential deterministic seeds to run (`seed_start .. seed_start + seeds`).
    pub seeds: u32,
    /// First deterministic seed (defaults to `1`).
    pub seed_start: u64,
    /// Typed arguments passed on every seed.
    pub args: Vec<CaseValue>,
    /// Invariant comparison operator.
    pub op: SimulateOp,
    /// Right-hand expected value / bound.
    pub expected: CaseValue,
}

/// A single directed capability edge in a Mermaid `flowchart` (`## Topology`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopologyEdge {
    /// Source node namespace or identifier (e.g. `examples/retry_broker` or `retry_broker`).
    pub from: String,
    /// Target Plate namespace (e.g. `std`, `std/alloc`).
    pub to: String,
    /// Optional explicit capability attenuation set drawn on the edge (`|alloc, rng|`, `|none|`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow: Option<BTreeSet<Effect>>,
}

/// Closed-world Plate dependency & capability topology parsed from a Mermaid `flowchart`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopologyDiagram {
    /// Directed capability edges drawn in the `flowchart` block.
    pub edges: Vec<TopologyEdge>,
}

/// A single request/response call step in an executable Mermaid `sequenceDiagram`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SequenceStep {
    /// Exported function invoked by this message (`Client->>Service: fn(args...)`).
    pub callee: String,
    /// Typed call arguments.
    pub args: Vec<CaseValue>,
    /// Expected return value (`Service-->>Client: expected`), or `None` for `_`/`any`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_return: Option<CaseValue>,
    /// Optional expected UTF-8 `stdout` attached via `Note ...: stdout "..."`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_stdout: Option<CaseValue>,
}

/// Multi-step interaction trace parsed from an executable Mermaid `sequenceDiagram`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SequenceScenario {
    /// Optional human label from `## Sequence: <label>` or `### Sequence: <label>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Optional deterministic seed applied to every step (`- Seed: <N>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// Ordered call/response steps executed against the compiled `.wasm`.
    pub steps: Vec<SequenceStep>,
}

/// Structured algebraic, round-trip, or differential property (`#### Property` / `#### Fuzz`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AlgebraicPropertyScenario {
    /// Number of deterministic seeded runs.
    pub seeds: u32,
    /// Quantified variable generators (`int`, `bytes`, `ascii`, `buf`).
    pub vars: Vec<FuzzVar>,
    /// Left-hand expression (may compose exported Wasm function calls).
    pub lhs: SExpr,
    /// Comparison operator (`==`, `!=`, `<`, `<=`, `>`, `>=`).
    pub op: SimulateOp,
    /// Right-hand expression (may compose exported Wasm function calls).
    pub rhs: SExpr,
}

/// Host state setup directive (`- Given ...`) inside a `#### Scenario:` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScenarioSetup {
    /// Seed a virtual database key (`db["k"] = "bytes"`).
    DbSet {
        /// Virtual database key.
        key: String,
        /// Initial value bytes.
        value: Vec<u8>,
    },
    /// Ensure a virtual database key is absent (`db["k"] is absent`).
    DbAbsent {
        /// Virtual database key.
        key: String,
    },
    /// Seed a virtual filesystem file (`fs["path"] = "bytes"`).
    FsSet {
        /// Virtual filesystem path.
        path: String,
        /// Initial file content bytes.
        value: Vec<u8>,
    },
    /// Register a mocked HTTP route (`http METHOD "url" -> status "body"`).
    HttpMock {
        /// HTTP method (e.g. `GET`, `POST`).
        method: String,
        /// Target URL.
        url: String,
        /// HTTP response status code.
        status: u16,
        /// HTTP response body bytes.
        body: Vec<u8>,
    },
    /// Set deterministic RNG/clock seed (`seed = N`).
    Seed(u64),
}

/// Post-execution assertion (`- Then ...`) inside a `#### Scenario:` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScenarioAssert {
    /// Exact typed return value equality (`returns == v`).
    ReturnsEq(CaseValue),
    /// Byte-substring containment on a `bytes` return value (`returns contains "..."`).
    ReturnsContains(Vec<u8>),
    /// HTTP response envelope status assertion (`status == 201`, Wasm Profile shorthand).
    StatusEq(u16),
    /// Captured UTF-8 `stdout` equality (`stdout == "..."`).
    StdoutEq(String),
    /// Post-invocation virtual database key equality (`db["k"] == "bytes"`).
    DbEq {
        /// Virtual database key.
        key: String,
        /// Expected byte value.
        value: Vec<u8>,
    },
    /// Post-invocation virtual database key absence (`db["k"] is absent`).
    DbAbsent {
        /// Virtual database key.
        key: String,
    },
    /// Post-invocation virtual filesystem file equality (`fs["path"] == "bytes"`).
    FsEq {
        /// Virtual filesystem path.
        path: String,
        /// Expected file content bytes.
        value: Vec<u8>,
    },
    /// Post-invocation virtual filesystem file absence (`fs["path"] is absent`).
    FsAbsent {
        /// Virtual filesystem path.
        path: String,
    },
}

/// Stateful host fixture scenario (`#### Scenario: <label>`) with `Given` / `When` / `Then` clauses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatefulScenario {
    /// Exported function invoked by `- When fn(...)`.
    pub callee: String,
    /// Optional human-readable scenario label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Virtual host state setup directives (`db`, `fs`, `http`, `seed`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub givens: Vec<ScenarioSetup>,
    /// Typed invocation arguments in parameter declaration order.
    pub args: Vec<CaseValue>,
    /// Post-invocation return, HTTP status, stdout, DB, and FS assertions.
    pub assertions: Vec<ScenarioAssert>,
}

/// Executable acceptance check inside a `scenarios { ... }` block or Markdown table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Scenario {
    /// Concrete scalar call assertion: `assert f(a, b) == expected`.
    AssertEq {
        /// Exported function name.
        callee: String,
        /// Constant integer arguments.
        args: Vec<i64>,
        /// Expected integer return value.
        expected: i64,
    },
    /// Rich typed call assertion supporting `bytes`, `buf`, `bool`, `enum`, `struct`, `seed`, and `stdout`.
    TypedCall(TypedCallScenario),
    /// Stateful host fixture scenario (`#### Scenario:`) over `SimDb`, `SimFs`, and `SimHttp`.
    Stateful(StatefulScenario),
    /// Exhaustive closed-world Mermaid `stateDiagram-v2` FSM check over `|State| x |Event|`.
    StateMachine(StateMachineScenario),
    /// Multi-step executable Mermaid `sequenceDiagram` interaction trace.
    Sequence(SequenceScenario),
    /// Closed-world Mermaid `flowchart` Plate capability/dependency topology check.
    Topology(TopologyDiagram),
    /// Multi-seed deterministic chaos simulation (`### Simulate (N seeds)`).
    Simulate(SimulateScenario),
    /// Quantified seeded property: `property(seeds: N) forall x in lo..=hi { f(...) == expr }`.
    Property(PropertyScenario),
    /// Structured `bytes`/`ascii`/`buf`/multi-var algebraic, round-trip, or differential property.
    AlgebraicProperty(AlgebraicPropertyScenario),
}
