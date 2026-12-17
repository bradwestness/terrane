//! VerifiedMark (`.trn.v.md`) boundary specification parser,
//! WebAssembly Interface Types (`.wit`) exporter, and end-to-end verifier checking
//! Terrane modules against capability boundaries, Z3 contracts, Wasm/fuel/arena budgets,
//! deterministic scenarios, and executable Mermaid diagrams.

pub mod ast;
mod bindings;
mod budget_stress;
pub mod docgen;
pub mod executable;
pub mod http_server;
pub mod http_wire;
pub mod linker;
pub mod markdown;
mod markdown_values;
mod mermaid_verify;
pub mod oci;
pub mod oci_http;
pub mod oci_ref;
pub mod oci_sha256;
pub mod oci_tar;
pub mod plate;
mod plate_discover;
pub mod plate_plan;
pub mod policy;
mod property_exec;
mod scenario_ast;
mod scenario_exec;
mod scenarios;
mod simulate;
pub mod test_runner;
pub mod verify;
mod verify_contracts;
pub mod wit;
pub mod workspace;

pub use ast::{
    AlgebraicPropertyScenario, Budget, CapabilityPolicy, CaseValue, DepSpec, ExpectFailure,
    ExportSpec, FuzzGen, FuzzVar, ParamSpec, PropertyScenario, RouteSpec, Scenario, ScenarioAssert,
    ScenarioSetup, ScenarioStep, SequenceScenario, SequenceStep, SimulateOp, SimulateScenario,
    Spec, SpecParseError, StateMachineScenario, StateMachineTransition, StatefulScenario,
    TopologyDiagram, TopologyEdge, TypeInvariant, TypedCallScenario,
};
pub use docgen::{DocGenReport, generate_api_docs, generate_api_docs_with_logo};
pub use executable::{
    PlateBuildResult, PlateExecResult, build_executable_plate, default_build_output_path,
    run_executable_plate, run_executable_plate_with_config,
};
pub use http_server::{HttpPlateServer, ServePlateConfig};
pub use http_wire::{HttpResponse, validate_routes};
pub use linker::{LinkedProgram, resolve_and_link};
pub use markdown::parse_markdown_spec;
pub use oci::{
    MEDIA_TYPE_OCI_MANIFEST, MEDIA_TYPE_PLATE_CONFIG, MEDIA_TYPE_PLATE_TAR,
    MEDIA_TYPE_WASM_COMPONENT, OciPullResult, OciPushResult, OciRef, default_oci_cache_dir,
    default_oci_plates_root, pull_plate_oci, push_plate_oci, resolve_oci_token,
};
pub use plate::{
    MAIN_FUNCTION_NAME, MAIN_SPEC_FILENAME, PLATE_FILENAME, PlateEntrypoint, PlateManifest,
    PlateMember, PlateSummary, ResolvedPlate, TRN_DIR_NAME, discover_plate, load_plate,
    parse_plate_manifest, read_module_source, resolve_spec_module_path,
};
pub use plate_discover::{resolve_linked_trn_source, resolve_plate_target};
pub use plate_plan::{PlateMemberMetadata, ResolvedPlatePlan, inspect_plate};
pub use policy::{
    apply_ancestor_plate_ceilings, apply_policy_ceiling, pack_cap_flags,
    resolve_ancestor_complexity_limits,
};
pub use test_runner::{
    TestSpecReport, TestSuiteReport, discover_test_specs, run_test_spec, run_test_suite,
};
pub use verify::{
    VerifyConfig, VerifyFailure, VerifyReport, check_path_complexity_diagnostics,
    verify_module_against_spec,
};
pub use wit::export_wit;
pub use workspace::{DirectoryVerifyReport, SpecCheckEntry, verify_directory};

/// Parses a VerifiedMark (`.trn.v.md`) specification into the canonical [`Spec`] AST.
pub fn parse_spec(input: &str) -> Result<Spec, SpecParseError> {
    parse_markdown_spec(input)
}

include!(concat!(env!("OUT_DIR"), "/embedded_std_specs.rs"));
