//! AST definitions for VerifiedMark (`.trn.v.md`) boundary specifications.

use crate::ir::{Effect, Type};
use crate::wasm::{SmtMode, TypedVal};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

/// Error returned while parsing a `.trn.v.md` specification document.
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

/// A parsed `.trn.v.md` specification defining the human-audited boundary of a Terrane module.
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
    /// Total executable acceptance, property, FSM, topology, simulation, and stateful scenarios.
    #[serde(default)]
    pub scenario_count: usize,
    /// Raw hydrated scenario batch TLV (`[u32 sc_cnt, (u8 kind, ...)*]`) from `cli/spec/hydrate`.
    #[serde(default, skip)]
    pub(crate) scenarios_tlv: Vec<u8>,
    /// Pre-encoded `spec_verify` export-contract overlay TLV from `cli/spec/hydrate_emit`.
    #[serde(default, skip)]
    pub(crate) exports_overlay_tlv: Vec<u8>,
    /// Pre-encoded `spec_verify` invariant entries (without leading count) from `cli/spec/hydrate_emit`.
    #[serde(default, skip)]
    pub(crate) invariants_overlay_entries: Vec<u8>,
    /// Optional zero-arg `() -> bool` `## Tests` exports for automatic execution inside `cli.wasm`.
    #[serde(default, skip)]
    pub(crate) auto_test_exports: Vec<String>,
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
    /// VerifiedMark 0.2 section presence bitmask (bit 0 = `## Imports`, bit 1 = `## Implements`).
    #[serde(default, skip)]
    pub v02_flags: u8,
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

/// Negative test expectation declared under `## Expect Failure` in a `.trn.v.md` test spec.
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
    /// Canonical lowered invariant S-expression referencing struct fields directly.
    pub expr: String,
}

/// Typed parameter declaration in a `.trn.v.md` export signature.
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
    pub requires: Vec<String>,
    /// Postconditions proved against the implementation by Z3.
    pub ensures: Vec<String>,
}

/// Hard resource and structural complexity ceilings verified against emitted Wasm and source.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Budget {
    /// Maximum permitted `.wasm` binary size in bytes.
    pub max_wasm_bytes: Option<usize>,
    /// Maximum permitted linear-memory arena bytes per invocation.
    pub max_arena_bytes: Option<u32>,
    /// Maximum permitted Wasm instruction fuel per invocation.
    pub max_fuel: Option<u64>,
    /// Optional SMT arithmetic proof mode (`unbounded`, `checked`, or `bv`) from `- Overflow:`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smt_mode: Option<SmtMode>,
    /// Maximum parameters per function (`- Max fn params: <= N`; default `8`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_fn_params: Option<u32>,
    /// Maximum decision branches per function (`- Max fn branches: <= N`; default `30`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_fn_branches: Option<u32>,
    /// Maximum nested loop depth per function (`- Max loop depth: <= N`; default `3`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_loop_depth: Option<u32>,
    /// Maximum source lines per function (`- Max fn lines: <= N`; default `150`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_fn_lines: Option<u32>,
    /// Maximum source lines per `.trn` file (`- Max file lines: <= N`; default `600`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_file_lines: Option<u32>,
}
