//! Executable Markdown (`.trn.md`) boundary specification parser,
//! WebAssembly Interface Types (`.wit`) exporter, and end-to-end verifier checking
//! Terrane modules against capability boundaries, Z3 contracts, Wasm/fuel/arena budgets,
//! deterministic scenarios, and executable Mermaid diagrams.

pub mod ast;
mod budget_stress;
pub mod docgen;
mod docgen_tlv;
mod eval;
mod expr_parser;
pub mod linker;
mod linker_callees;
mod linker_rewrite;
pub mod markdown;
mod markdown_cases;
mod markdown_helpers;
mod markdown_mermaid;
mod markdown_scenarios;
mod markdown_state;
mod markdown_values;
mod mermaid_verify;
mod mermaid_verify_extra;
pub mod parser;
pub mod plate;
pub mod policy;
mod property_exec;
mod property_gen;
mod property_parse;
mod req_bounds;
mod scenarios;
mod simulate;
pub mod verify;
mod verify_contracts;
pub mod wit;
pub mod workspace;

pub use ast::{
    AlgebraicPropertyScenario, Budget, CapabilityPolicy, CaseValue, DepSpec, ExportSpec, FuzzGen,
    FuzzVar, ParamSpec, PropertyScenario, Scenario, SequenceScenario, SequenceStep, SimulateOp,
    SimulateScenario, Spec, StateMachineScenario, StateMachineTransition, TopologyDiagram,
    TopologyEdge, TypedCallScenario,
};
pub use docgen::{DocGenReport, generate_api_docs};
pub use linker::{LinkedProgram, resolve_and_link};
pub use markdown::parse_markdown_spec;
pub use parser::SpecParseError;
pub use plate::{
    PLATE_FILENAME, PlateManifest, PlateMember, PlateSummary, ResolvedPlate, discover_plate,
    load_plate, parse_plate_manifest,
};
pub use policy::{POLICY_FILENAME, apply_policy_ceiling};
pub use verify::{VerifyConfig, VerifyFailure, VerifyReport, verify_module_against_spec};
pub use wit::export_wit;
pub use workspace::{DirectoryVerifyReport, SpecCheckEntry, verify_directory};

/// Parses an Executable Markdown (`.trn.md`) specification into the canonical [`Spec`] AST.
pub fn parse_spec(input: &str) -> Result<Spec, SpecParseError> {
    parse_markdown_spec(input)
}
