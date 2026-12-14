//! Human-readable `.trnspec` parser, WebAssembly Interface Types (`.wit`) exporter,
//! and end-to-end verifier checking Terrane modules against capability boundaries,
//! Z3 contracts, Wasm/fuel/arena budgets, and deterministic scenarios.

pub mod ast;
mod eval;
mod expr_parser;
mod lexer;
pub mod parser;
mod scenarios;
pub mod verify;
pub mod wit;

pub use ast::{Budget, CapabilityPolicy, ExportSpec, ParamSpec, PropertyScenario, Scenario, Spec};
pub use parser::{SpecParseError, parse_spec};
pub use verify::{VerifyConfig, VerifyFailure, VerifyReport, verify_module_against_spec};
pub use wit::export_wit;
