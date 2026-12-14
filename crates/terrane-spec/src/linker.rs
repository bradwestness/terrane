//! Capability-attenuated cross-plate linker & call-graph tree-shaker.
//!
//! Resolves `## Dependencies` plates, verifies BLAKE3 Merkle hash pins, enforces per-dependency
//! capability attenuation (`allow: ...`), overlays imported `.trnspec.md` contracts, and merges
//! **only** transitively reachable dependency functions & structs into a single linked `Module`.

use crate::ast::{DepSpec, Spec};
use crate::linker_rewrite::{
    collect_fn_callees, mangle_struct_name, rewrite_dep_function, rewrite_type,
};
use crate::plate::{PlateMember, PlateSummary, ResolvedPlate, discover_plate};
use crate::verify::VerifyFailure;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use terrane_ir::{Effect, FieldDef, Function, Module, StructDef};

/// Output of linking a consumer module against its declared plate dependencies.
#[derive(Debug, Clone)]
pub struct LinkedProgram {
    /// Linked, tree-shaken `Module` ready for checking, modular Z3 proof, and Wasm emission.
    pub module: Module,
    /// Names of the consumer's own (local) functions.
    pub local_functions: BTreeSet<String>,
    /// Qualified names of imported dependency functions pulled in by tree-shaking.
    pub imported_functions: Vec<String>,
    /// Summaries (including BLAKE3 Merkle roots) of all resolved plates.
    pub resolved_plates: Vec<PlateSummary>,
}

struct BoundMember<'a> {
    plate_name: &'a str,
    allow: Option<&'a BTreeSet<Effect>>,
    member: &'a PlateMember,
}

/// Resolves all plates declared in `spec.deps`, enforces BLAKE3 pins & capability attenuation,
/// and tree-shakes reachable dependency functions & structs into `module`.
pub fn resolve_and_link(
    spec: &Spec,
    module: &Module,
    search_roots: &[(PathBuf, PathBuf)],
) -> Result<LinkedProgram, Vec<VerifyFailure>> {
    let local_functions: BTreeSet<String> =
        module.functions.iter().map(|f| f.name.clone()).collect();
    if spec.deps.is_empty() {
        return Ok(LinkedProgram {
            module: module.clone(),
            local_functions,
            imported_functions: Vec::new(),
            resolved_plates: Vec::new(),
        });
    }

    let loaded = load_and_verify_plates(&spec.deps, search_roots)?;
    let mut member_map: BTreeMap<String, BoundMember<'_>> = BTreeMap::new();
    for (dep, plate) in &loaded {
        for (ns, member) in &plate.members {
            member_map.insert(
                ns.clone(),
                BoundMember {
                    plate_name: &dep.plate,
                    allow: dep.allow.as_ref(),
                    member,
                },
            );
        }
    }

    let shaken = tree_shake_dependencies(module, &member_map)?;

    let mut combined_structs = module.structs.clone();
    combined_structs.extend(shaken.structs);
    let mut combined_fns = module.functions.clone();
    combined_fns.extend(shaken.functions);

    let resolved_plates = loaded.iter().map(|(_, p)| p.summary()).collect();
    Ok(LinkedProgram {
        module: Module {
            name: module.name.clone(),
            structs: combined_structs,
            functions: combined_fns,
        },
        local_functions,
        imported_functions: shaken.names,
        resolved_plates,
    })
}

fn load_and_verify_plates(
    deps: &[DepSpec],
    search_roots: &[(PathBuf, PathBuf)],
) -> Result<Vec<(DepSpec, ResolvedPlate)>, Vec<VerifyFailure>> {
    let mut failures = Vec::new();
    let mut loaded = Vec::with_capacity(deps.len());
    for dep in deps {
        match discover_plate(&dep.plate, search_roots) {
            Ok(plate) => {
                if let Some(ref pin) = dep.hash
                    && !plate.merkle_hash.starts_with(pin.as_str())
                {
                    failures.push(dep_fail(format!(
                        "plate '{}' BLAKE3 Merkle hash mismatch: expected prefix '{}', got '{}'",
                        dep.plate, pin, plate.merkle_hash
                    )));
                }
                loaded.push((dep.clone(), plate));
            }
            Err(e) => failures.push(dep_fail(e)),
        }
    }
    if failures.is_empty() {
        Ok(loaded)
    } else {
        Err(failures)
    }
}

struct TreeShaken {
    structs: Vec<StructDef>,
    functions: Vec<Function>,
    names: Vec<String>,
}

fn tree_shake_dependencies(
    module: &Module,
    member_map: &BTreeMap<String, BoundMember<'_>>,
) -> Result<TreeShaken, Vec<VerifyFailure>> {
    let mut failures = Vec::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for func in &module.functions {
        for callee in collect_fn_callees(func) {
            if callee.contains("::") && seen.insert(callee.clone()) {
                queue.push_back(callee);
            }
        }
    }

    let mut imported_fns = Vec::new();
    let mut imported_names = Vec::new();
    let mut imported_structs: BTreeMap<String, StructDef> = BTreeMap::new();

    while let Some(qname) = queue.pop_front() {
        let Some((ns, fname)) = qname.rsplit_once("::") else {
            continue;
        };
        let Some(bound) = member_map.get(ns) else {
            failures.push(dep_fail(format!(
                "unresolved qualified call '{qname}': module '{ns}' is not provided by any declared dependency plate"
            )));
            continue;
        };
        let Some(raw_fn) = bound
            .member
            .module
            .functions
            .iter()
            .find(|f| f.name == fname)
        else {
            failures.push(dep_fail(format!(
                "function '{fname}' not found in dependency module '{ns}' (plate '{}')",
                bound.plate_name
            )));
            continue;
        };

        check_attenuation(&qname, raw_fn, bound, &mut failures);
        let struct_map = import_member_structs(ns, &bound.member.module, &mut imported_structs);
        let mut linked_fn = rewrite_dep_function(raw_fn, ns, &struct_map);
        overlay_dep_spec_contracts(bound.member, fname, &mut linked_fn);

        for callee in collect_fn_callees(&linked_fn) {
            if callee.contains("::") && seen.insert(callee.clone()) {
                queue.push_back(callee);
            }
        }
        imported_names.push(qname);
        imported_fns.push(linked_fn);
    }

    if failures.is_empty() {
        Ok(TreeShaken {
            structs: imported_structs.into_values().collect(),
            functions: imported_fns,
            names: imported_names,
        })
    } else {
        Err(failures)
    }
}

fn check_attenuation(
    qname: &str,
    raw_fn: &Function,
    bound: &BoundMember<'_>,
    failures: &mut Vec<VerifyFailure>,
) {
    if let Some(allowed) = bound.allow {
        for &eff in &raw_fn.effects {
            if !allowed.contains(&eff) {
                failures.push(dep_fail(format!(
                    "capability attenuation violation: '{qname}' requires '{eff}', which is not permitted by dependency '{}' (allow: {})",
                    bound.plate_name,
                    format_effects(allowed)
                )));
            }
        }
    }
}

fn import_member_structs(
    ns: &str,
    dep_mod: &Module,
    imported_structs: &mut BTreeMap<String, StructDef>,
) -> BTreeMap<String, String> {
    let struct_map: BTreeMap<String, String> = dep_mod
        .structs
        .iter()
        .map(|s| (s.name.clone(), mangle_struct_name(ns, &s.name)))
        .collect();
    for st in &dep_mod.structs {
        let mangled = struct_map[&st.name].clone();
        imported_structs
            .entry(mangled.clone())
            .or_insert_with(|| StructDef {
                name: mangled,
                fields: st
                    .fields
                    .iter()
                    .map(|f| FieldDef {
                        name: f.name.clone(),
                        ty: rewrite_type(&f.ty, &struct_map),
                    })
                    .collect(),
                span: st.span,
            });
    }
    struct_map
}

fn dep_fail(message: String) -> VerifyFailure {
    VerifyFailure {
        stage: "dependencies".to_owned(),
        message,
        witness: None,
    }
}

fn format_effects(set: &BTreeSet<Effect>) -> String {
    if set.is_empty() {
        "none".to_owned()
    } else {
        set.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn overlay_dep_spec_contracts(member: &PlateMember, fname: &str, func: &mut Function) {
    if let Some(exp) = member.spec.exports.iter().find(|e| e.name == fname) {
        if !exp.requires.is_empty() {
            func.requires.clone_from(&exp.requires);
        }
        if !exp.ensures.is_empty() {
            func.ensures.clone_from(&exp.ensures);
        }
    }
}
