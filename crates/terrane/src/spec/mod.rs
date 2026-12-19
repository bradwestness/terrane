//! VerifiedMark (`.trn.v.md`) boundary specification parser, AST, WebAssembly Interface Types
//! (`.wit`) exporter, and end-to-end verifier checking Terrane modules against capability
//! boundaries, Z3 contracts, Wasm/fuel/arena budgets, deterministic scenarios, and executable
//! Mermaid diagrams.

pub mod executable;
pub mod http_server;
pub mod linker;
pub mod oci;
pub mod plate;
pub mod policy;
pub mod test_runner;
pub mod verify;
pub mod workspace;

pub use executable::{
    PlateBuildResult, PlateExecResult, build_executable_plate, build_executable_plate_with_mode,
    default_build_output_path, run_executable_plate, run_executable_plate_with_config,
};
pub use http_server::{HttpPlateServer, HttpResponse, ServePlateConfig, validate_routes};
pub use linker::{
    LinkedProgram, PlateMemberMetadata, ResolvedPlatePlan, inspect_plate, resolve_and_link,
    resolve_linked_trn_source,
};
pub use oci::{
    MEDIA_TYPE_OCI_MANIFEST, MEDIA_TYPE_PLATE_TAR, MEDIA_TYPE_WASM_COMPONENT, OciPullResult,
    OciPushResult, OciRef, default_oci_cache_dir, default_oci_plates_root, pull_plate_oci,
    push_plate_oci, resolve_oci_token,
};
pub use plate::{
    MAIN_FUNCTION_NAME, MAIN_SPEC_FILENAME, PLATE_FILENAME, PlateEntrypoint, PlateManifest,
    PlateSummary, TRN_DIR_NAME, parse_plate_manifest, read_module_source, resolve_plate_target,
    resolve_spec_module_path,
};
pub use policy::{
    apply_ancestor_plate_ceilings, apply_policy_ceiling, collect_ancestor_bindings, pack_cap_flags,
    resolve_ancestor_complexity_limits,
};
pub use test_runner::{eval_expect_failure, infer_plate_search_roots};
pub use verify::{
    VerifyConfig, VerifyFailure, VerifyReport, check_path_complexity_diagnostics,
    verify_module_against_spec,
};
pub use workspace::{
    DirectoryVerifyReport, DocGenReport, SpecCheckEntry, generate_api_docs,
    generate_api_docs_with_logo, verify_directory,
};

use crate::ir::{Effect, Type};
use crate::wasm::{RuntimeError, SmtMode, TypedVal, tlv::TlvReader};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

include!(concat!(env!("OUT_DIR"), "/embedded_std_specs.rs"));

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
    /// Module-level struct invariants (`## Invariants`).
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
    /// Raw `[u32 cnt, (u32 alias, u32 path, i64 allow_mask)*]` TLV for `## Imports`.
    #[serde(default, skip)]
    pub(crate) v02_imports_tlv: Vec<u8>,
    /// Raw `[u32 cnt, (u32 target, u32 iface)*]` TLV for `## Implements`.
    #[serde(default, skip)]
    pub(crate) v02_implements_tlv: Vec<u8>,
    /// Raw v0.3 sequence participants & call receivers TLV (`v02_flags` bit 2).
    #[serde(default, skip)]
    pub(crate) v03_seq_meta_tlv: Vec<u8>,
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
#[serde(default)]
pub struct Budget {
    /// Maximum permitted `.wasm` binary size in bytes.
    pub max_wasm_bytes: Option<usize>,
    /// Maximum permitted linear-memory arena bytes per invocation.
    pub max_arena_bytes: Option<u32>,
    /// Maximum permitted Wasm instruction fuel per invocation.
    pub max_fuel: Option<u64>,
    /// Optional SMT arithmetic proof mode (`unbounded`, `checked`, or `bv`) from `- Overflow:`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smt_mode: Option<SmtMode>,
    /// Maximum parameters per function (`- Max fn params: <= N`; default `8`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fn_params: Option<u32>,
    /// Maximum decision branches per function (`- Max fn branches: <= N`; default `30`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fn_branches: Option<u32>,
    /// Maximum nested loop depth per function (`- Max loop depth: <= N`; default `3`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_loop_depth: Option<u32>,
    /// Maximum source lines per function (`- Max fn lines: <= N`; default `150`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_fn_lines: Option<u32>,
    /// Maximum source lines per `.trn` file (`- Max file lines: <= N`; default `600`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_file_lines: Option<u32>,
}

pub(crate) fn md_err(line: usize, msg: impl Into<String>) -> SpecParseError {
    SpecParseError {
        line: line.max(1),
        col: 1,
        message: msg.into(),
    }
}
impl Spec {
    /// Populates automatic zero-arg `() -> bool` / `() -> unit` test exports for `terrane test`.
    pub fn enable_auto_test_exports(&mut self) {
        self.auto_test_exports = self
            .exports
            .iter()
            .filter(|e| e.params.is_empty() && matches!(e.ret, Type::Bool | Type::Unit))
            .map(|e| e.name.clone())
            .collect();
    }
}
/// Parses a VerifiedMark (`.trn.v.md`) specification via self-hosted `cli.wasm`.
pub fn parse_spec(input: &str) -> Result<Spec, SpecParseError> {
    parse_markdown_spec(input)
}
/// Parses a VerifiedMark (`.trn.v.md`) specification into a [`Spec`].
pub fn parse_markdown_spec(input: &str) -> Result<Spec, SpecParseError> {
    let raw = crate::wasm::call_cli_bytes(
        "parse_spec_full",
        &[crate::wasm::WasmArg::Bytes(input.as_bytes())],
        1_000_000_000,
    )
    .map_err(|e| {
        md_err(
            1,
            format!("self-hosted cli.wasm::parse_spec_full failed: {e}"),
        )
    })?;
    let rt_err = |e: RuntimeError| md_err(1, format!("parse_spec_full TLV decode failed: {e}"));
    let mut r = TlvReader::new(&raw, "parse_spec_full");
    if r.read_u8().map_err(rt_err)? != 0 {
        let line = r.read_u32().map_err(rt_err)?;
        let msg = String::from_utf8(r.rest().to_vec())
            .map_err(|e| md_err(line, format!("invalid UTF-8 error message: {e}")))?;
        return Err(md_err(line, msg));
    }
    decode_spec_inner(&mut r).map_err(rt_err)
}
fn decode_spec_inner(r: &mut TlvReader<'_>) -> Result<Spec, RuntimeError> {
    use crate::spec::policy::mask_to_effects;
    let (name, doc, has_allowlist) = (r.read_str()?, r.read_opt_str()?, r.read_u8()? != 0);
    let (allow_mask, deny_mask) = (
        u16::try_from(r.read_u16()?).unwrap_or(0),
        u16::try_from(r.read_u16()?).unwrap_or(0),
    );
    let (max_wasm, max_arena, max_fuel) = (r.read_i64()?, r.read_i64()?, r.read_i64()?);
    let (smt_explicit, smt_bits) = (r.read_u8()? != 0, r.read_u8()?);
    let (is_test_spec, is_interface) = (r.read_u8()? != 0, r.read_u8()? != 0);
    let expect_failure = (r.read_u8()? != 0)
        .then(|| {
            Ok::<_, RuntimeError>(ExpectFailure {
                stage: r.read_str()?,
                contains: r.read_opt_str()?,
            })
        })
        .transpose()?;
    let (deps, constants, invariants, exports, bindings, routes) = decode_spec_sections(r)?;
    let (scenarios_tlv, exports_overlay_tlv, invariants_overlay_entries) =
        (r.read_bytes()?, r.read_bytes()?, r.read_bytes()?);
    let scenario_count = scenarios_tlv
        .get(..4)
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map_or(0, |b| u32::from_le_bytes(b) as usize);
    let [
        max_fn_params,
        max_fn_branches,
        max_loop_depth,
        max_fn_lines,
        max_file_lines,
    ] = if r.rest().is_empty() {
        [None; 5]
    } else {
        crate::spec::policy::read_complexity_limits(r)?
    };
    let (v02_flags, [v02_imports_tlv, v02_implements_tlv, v03_seq_meta_tlv]) =
        decode_v02_v03_trailers(r)?;
    r.expect_eof()?;
    Ok(Spec {
        name,
        version: "v1".to_owned(),
        doc,
        capabilities: CapabilityPolicy {
            has_allowlist,
            allow: mask_to_effects(allow_mask),
            deny: mask_to_effects(deny_mask),
        },
        deps,
        constants,
        invariants,
        exports,
        budget: Budget {
            max_wasm_bytes: (max_wasm >= 0).then(|| usize::try_from(max_wasm).unwrap_or(0)),
            max_arena_bytes: (max_arena >= 0).then(|| u32::try_from(max_arena).unwrap_or(0)),
            max_fuel: (max_fuel >= 0).then(|| u64::try_from(max_fuel).unwrap_or(0)),
            smt_mode: smt_explicit.then(|| SmtMode::from_bits(u64::from(smt_bits))),
            max_fn_params,
            max_fn_branches,
            max_loop_depth,
            max_fn_lines,
            max_file_lines,
        },
        scenario_count,
        scenarios_tlv,
        exports_overlay_tlv,
        invariants_overlay_entries,
        auto_test_exports: Vec::new(),
        is_test_spec,
        is_interface,
        bindings,
        expect_failure,
        routes,
        v02_flags,
        v02_imports_tlv,
        v02_implements_tlv,
        v03_seq_meta_tlv,
    })
}
fn decode_v02_v03_trailers(r: &mut TlvReader<'_>) -> Result<(u8, [Vec<u8>; 3]), RuntimeError> {
    let flags = if r.rest().is_empty() { 0 } else { r.read_u8()? };
    let mut slice_tlv = |bit: u8, f: &dyn Fn(&mut TlvReader<'_>) -> Result<(), RuntimeError>| {
        if (flags & bit) == 0 || r.rest().is_empty() {
            return Ok(Vec::new());
        }
        let start = r.rest();
        f(r)?;
        Ok(start[..start.len() - r.rest().len()].to_vec())
    };
    let imports = slice_tlv(1, &|r| {
        for _ in 0..r.read_u32()? {
            let _ = (r.read_bytes()?, r.read_bytes()?, r.read_i64()?);
        }
        Ok(())
    })?;
    let ifaces = slice_tlv(2, &|r| {
        for _ in 0..r.read_u32()? {
            let _ = (r.read_bytes()?, r.read_bytes()?);
        }
        Ok(())
    })?;
    let seq = slice_tlv(4, &|r| {
        for _ in 0..r.read_u32()? {
            for _ in 0..2 {
                for _ in 0..r.read_u32()? {
                    let _ = (r.read_bytes()?, r.read_bytes()?);
                }
            }
        }
        Ok(())
    })?;
    Ok((flags, [imports, ifaces, seq]))
}
type SpecSections = (
    Vec<DepSpec>,
    BTreeMap<String, TypedVal>,
    Vec<TypeInvariant>,
    Vec<ExportSpec>,
    BTreeMap<String, String>,
    Vec<RouteSpec>,
);

fn decode_spec_sections(r: &mut TlvReader<'_>) -> Result<SpecSections, RuntimeError> {
    use crate::spec::policy::mask_to_effects;
    let deps = r.read_vec(|r| {
        let (plate, hash, m) = (r.read_str()?, r.read_opt_str()?, r.read_u32()?);
        Ok(DepSpec {
            plate,
            hash,
            allow: (m != u32::MAX as usize).then(|| mask_to_effects(u16::try_from(m).unwrap_or(0))),
        })
    })?;
    let constants = r
        .read_vec(|r| {
            Ok((
                r.read_str()?,
                crate::wasm::typed_val::decode_typed_val_reader(r, true)?,
            ))
        })?
        .into_iter()
        .collect();
    let invariants = r.read_vec(|r| {
        Ok(TypeInvariant {
            type_name: r.read_str()?,
            expr: r.read_str()?,
        })
    })?;
    let exports = r.read_vec(|r| {
        let (name, doc) = (r.read_str()?, r.read_opt_str()?);
        let params = r.read_vec(|r| {
            Ok(ParamSpec {
                name: r.read_str()?,
                ty: Type::from_name(r.read_str()?),
                doc: r.read_opt_str()?,
            })
        })?;
        Ok(ExportSpec {
            name,
            doc,
            params,
            ret: Type::from_name(r.read_str()?),
            requires: r.read_str_list()?,
            ensures: r.read_str_list()?,
        })
    })?;
    let bindings = r.read_str_map()?;
    let routes = r.read_vec(|r| {
        Ok(RouteSpec {
            method: r.read_str()?,
            path: r.read_str()?,
            handler: r.read_str()?,
        })
    })?;
    Ok((deps, constants, invariants, exports, bindings, routes))
}
