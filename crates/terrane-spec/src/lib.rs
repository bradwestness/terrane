//! Human-readable `.trnspec` and Executable Markdown (`.trnspec.md`) parsers,
//! WebAssembly Interface Types (`.wit`) exporter, and end-to-end verifier checking
//! Terrane modules against capability boundaries, Z3 contracts, Wasm/fuel/arena budgets,
//! and deterministic scenarios.

pub mod ast;
mod eval;
mod expr_parser;
mod lexer;
pub mod markdown;
mod markdown_helpers;
mod markdown_scenarios;
pub mod parser;
pub mod policy;
mod scenarios;
pub mod verify;
pub mod wit;
pub mod workspace;

pub use ast::{Budget, CapabilityPolicy, ExportSpec, ParamSpec, PropertyScenario, Scenario, Spec};
pub use markdown::parse_markdown_spec;
pub use parser::{SpecParseError, parse_trnspec};
pub use policy::{POLICY_FILENAME, POLICY_TRNSPEC_FILENAME, apply_policy_ceiling};
pub use verify::{VerifyConfig, VerifyFailure, VerifyReport, verify_module_against_spec};
pub use wit::export_wit;
pub use workspace::{DirectoryVerifyReport, SpecCheckEntry, verify_directory};

/// Auto-detects and parses either an Executable Markdown (`.trnspec.md`) or compact DSL
/// (`.trnspec`) specification into the canonical [`Spec`] AST.
pub fn parse_spec(input: &str) -> Result<Spec, SpecParseError> {
    let trimmed = input.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with('#') {
        parse_markdown_spec(input)
    } else {
        parse_trnspec(input)
    }
}
