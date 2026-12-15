//! Capability-attenuated cross-plate linker & call-graph tree-shaker.
//!
//! Resolves `## Dependencies` plates (including transitive plate dependencies), verifies BLAKE3
//! Merkle hash pins on every direct and transitive edge, enforces monotonic per-call-edge
//! capability attenuation (`allow: ...`), blocks phantom direct calls to undeclared transitive
//! plates, overlays imported `.trn.md` contracts, and merges **only** transitively reachable
//! dependency functions & structs into a single linked `Module`.

use crate::ast::{DepSpec, Spec};
use crate::linker_callees::collect_fn_callees;
use crate::linker_rewrite::{mangle_struct_name, rewrite_dep_function, rewrite_type};
use crate::plate::{PlateMember, PlateSummary, ResolvedPlate, discover_plate};
use crate::policy::{effects_to_mask, mask_to_effects};
use crate::verify::VerifyFailure;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use terrane_ir::{Effect, EnumDef, FieldDef, Function, Module, StructDef, VariantDef};
use terrane_wasm::check_module_caps_self_hosted;

/// Output of linking a consumer module against its declared plate dependencies.
#[derive(Debug, Clone)]
pub struct LinkedProgram {
    /// Linked, tree-shaken `Module` ready for checking, modular Z3 proof, and Wasm emission.
    pub module: Module,
    /// Names of the consumer's own (local) functions.
    pub local_functions: BTreeSet<String>,
    /// Qualified names of imported dependency functions pulled in by tree-shaking.
    pub imported_functions: Vec<String>,
    /// Summaries (including BLAKE3 Merkle roots) of all resolved direct plates.
    pub resolved_plates: Vec<PlateSummary>,
}

struct PlateCatalog {
    plates: BTreeMap<String, ResolvedPlate>,
    direct_members: BTreeMap<String, (String, Option<BTreeSet<Effect>>)>,
}

impl PlateCatalog {
    fn resolve_callee(
        &self,
        caller_plate: &str,
        caller_member: &PlateMember,
        caller_allow: Option<&BTreeSet<Effect>>,
        target_ns: &str,
    ) -> Option<(String, Option<BTreeSet<Effect>>)> {
        // Check explicit `## Dependencies` on the caller module first so its declared
        // `allow:` attenuation narrows even when both modules live inside a parent meta-plate.
        for sub_dep in &caller_member.spec.deps {
            if let Some(plate) = self.plates.get(&sub_dep.plate)
                && plate.members.contains_key(target_ns)
            {
                let eff_allow = intersect_allow(caller_allow, sub_dep.allow.as_ref());
                return Some((sub_dep.plate.clone(), eff_allow));
            }
        }
        // Otherwise allow sibling calls within the same resolved plate under the caller's ceiling.
        if let Some(plate) = self.plates.get(caller_plate)
            && plate.members.contains_key(target_ns)
        {
            return Some((caller_plate.to_owned(), caller_allow.cloned()));
        }
        None
    }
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
    let resolved_plates = loaded.iter().map(|(_, p)| p.summary()).collect();
    let catalog = build_plate_catalog(loaded, search_roots)?;
    let shaken = tree_shake_dependencies(module, &catalog)?;

    let mut combined_structs = module.structs.clone();
    combined_structs.extend(shaken.structs);
    let mut combined_enums = module.enums.clone();
    combined_enums.extend(shaken.enums);
    let mut combined_fns = module.functions.clone();
    combined_fns.extend(shaken.functions);

    Ok(LinkedProgram {
        module: Module {
            name: module.name.clone(),
            structs: combined_structs,
            enums: combined_enums,
            consts: module.consts.clone(),
            functions: combined_fns,
        },
        local_functions,
        imported_functions: shaken.names,
        resolved_plates,
    })
}

fn verify_plate_hash(dep: &DepSpec, plate: &ResolvedPlate, failures: &mut Vec<VerifyFailure>) {
    if let Some(ref pin) = dep.hash
        && !plate.merkle_hash.starts_with(pin.as_str())
    {
        failures.push(dep_fail(format!(
            "plate '{}' BLAKE3 Merkle hash mismatch: expected prefix '{}', got '{}'",
            dep.plate, pin, plate.merkle_hash
        )));
    }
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
                verify_plate_hash(dep, &plate, &mut failures);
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

fn intersect_allow(
    parent: Option<&BTreeSet<Effect>>,
    child: Option<&BTreeSet<Effect>>,
) -> Option<BTreeSet<Effect>> {
    match (parent, child) {
        (Some(p), Some(c)) => Some(p.intersection(c).copied().collect()),
        (Some(p), None) => Some(p.clone()),
        (None, Some(c)) => Some(c.clone()),
        (None, None) => None,
    }
}

fn build_plate_catalog(
    loaded: Vec<(DepSpec, ResolvedPlate)>,
    search_roots: &[(PathBuf, PathBuf)],
) -> Result<PlateCatalog, Vec<VerifyFailure>> {
    let mut plates: BTreeMap<String, ResolvedPlate> = BTreeMap::new();
    let mut direct_members: BTreeMap<String, (String, Option<BTreeSet<Effect>>)> = BTreeMap::new();
    let mut pending: VecDeque<DepSpec> = VecDeque::new();
    let mut failures = Vec::new();

    for (dep, plate) in loaded {
        for (ns, member) in &plate.members {
            for sub_dep in &member.spec.deps {
                pending.push_back(sub_dep.clone());
            }
            direct_members
                .entry(ns.clone())
                .and_modify(|(_, existing_allow)| {
                    *existing_allow = intersect_allow(existing_allow.as_ref(), dep.allow.as_ref());
                })
                .or_insert_with(|| (dep.plate.clone(), dep.allow.clone()));
        }
        plates.insert(dep.plate, plate);
    }

    while let Some(sub_dep) = pending.pop_front() {
        if let Some(existing) = plates.get(&sub_dep.plate) {
            verify_plate_hash(&sub_dep, existing, &mut failures);
            continue;
        }
        match discover_plate(&sub_dep.plate, search_roots) {
            Ok(plate) => {
                verify_plate_hash(&sub_dep, &plate, &mut failures);
                for member in plate.members.values() {
                    for next_dep in &member.spec.deps {
                        pending.push_back(next_dep.clone());
                    }
                }
                plates.insert(sub_dep.plate, plate);
            }
            Err(e) => failures.push(dep_fail(e)),
        }
    }

    if failures.is_empty() {
        Ok(PlateCatalog {
            plates,
            direct_members,
        })
    } else {
        Err(failures)
    }
}

struct TreeShaken {
    structs: Vec<StructDef>,
    enums: Vec<EnumDef>,
    functions: Vec<Function>,
    names: Vec<String>,
}

struct CallEdge {
    qname: String,
    plate_name: String,
    allow: Option<BTreeSet<Effect>>,
    cross_module: bool,
}

fn enqueue_root_callees(
    module: &Module,
    catalog: &PlateCatalog,
    queue: &mut VecDeque<CallEdge>,
    failures: &mut Vec<VerifyFailure>,
) {
    for func in &module.functions {
        for callee in collect_fn_callees(func) {
            let Some((ns, _)) = callee.rsplit_once("::") else {
                continue;
            };
            let Some((plate_name, allow)) = catalog.direct_members.get(ns) else {
                failures.push(dep_fail(format!(
                    "unresolved qualified call '{callee}': module '{ns}' is not provided by any declared dependency plate"
                )));
                continue;
            };
            queue.push_back(CallEdge {
                qname: callee,
                plate_name: plate_name.clone(),
                allow: allow.clone(),
                cross_module: true,
            });
        }
    }
}

fn tree_shake_dependencies(
    module: &Module,
    catalog: &PlateCatalog,
) -> Result<TreeShaken, Vec<VerifyFailure>> {
    let mut failures = Vec::new();
    let mut queue: VecDeque<CallEdge> = VecDeque::new();
    let mut visited_edges: BTreeSet<(String, Option<BTreeSet<Effect>>)> = BTreeSet::new();
    let mut emitted: BTreeSet<String> = BTreeSet::new();
    let mut imported_fns = Vec::new();
    let mut imported_names = Vec::new();
    let mut imported_structs: BTreeMap<String, StructDef> = BTreeMap::new();
    let mut imported_enums: BTreeMap<String, EnumDef> = BTreeMap::new();

    enqueue_root_callees(module, catalog, &mut queue, &mut failures);

    while let Some(edge) = queue.pop_front() {
        let Some((ns, fname)) = edge.qname.rsplit_once("::") else {
            continue;
        };
        let Some(member) = catalog
            .plates
            .get(&edge.plate_name)
            .and_then(|p| p.members.get(ns))
        else {
            failures.push(dep_fail(format!(
                "unresolved qualified call '{}': module '{ns}' not found in plate '{}'",
                edge.qname, edge.plate_name
            )));
            continue;
        };
        let Some(raw_fn) = member.module.functions.iter().find(|f| f.name == fname) else {
            failures.push(dep_fail(format!(
                "function '{fname}' not found in dependency module '{ns}' (plate '{}')",
                edge.plate_name
            )));
            continue;
        };
        if edge.cross_module && !member.spec.exports.iter().any(|e| e.name == fname) {
            failures.push(dep_fail(format!(
                "visibility violation: function '{fname}' in module '{ns}' (plate '{}') is private (not exported in '{ns}.trn.md')",
                edge.plate_name
            )));
            continue;
        }
        if !visited_edges.insert((edge.qname.clone(), edge.allow.clone())) {
            continue;
        }

        check_attenuation(
            &edge.qname,
            raw_fn,
            &edge.plate_name,
            edge.allow.as_ref(),
            &mut failures,
        );
        let type_map = import_member_types(
            ns,
            &member.module,
            &mut imported_structs,
            &mut imported_enums,
        );
        let const_map: BTreeMap<String, terrane_ir::ConstVal> = member
            .module
            .consts
            .iter()
            .map(|c| (c.name.clone(), c.value.clone()))
            .collect();
        let mut linked_fn = rewrite_dep_function(raw_fn, ns, &type_map, &const_map);
        overlay_dep_spec_contracts(member, fname, &mut linked_fn);

        for callee in collect_fn_callees(&linked_fn) {
            let Some((callee_ns, _)) = callee.rsplit_once("::") else {
                continue;
            };
            let cross_module = callee_ns != ns;
            if let Some((target_plate, target_allow)) =
                catalog.resolve_callee(&edge.plate_name, member, edge.allow.as_ref(), callee_ns)
            {
                queue.push_back(CallEdge {
                    qname: callee,
                    plate_name: target_plate,
                    allow: target_allow,
                    cross_module,
                });
            } else {
                failures.push(dep_fail(format!(
                    "unresolved transitive call '{callee}' from '{}': module '{callee_ns}' is not declared in '{ns}' dependencies",
                    edge.qname
                )));
            }
        }

        if emitted.insert(edge.qname.clone()) {
            imported_names.push(edge.qname);
            imported_fns.push(linked_fn);
        }
    }

    if failures.is_empty() {
        Ok(TreeShaken {
            structs: imported_structs.into_values().collect(),
            enums: imported_enums.into_values().collect(),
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
    plate_name: &str,
    allow: Option<&BTreeSet<Effect>>,
    failures: &mut Vec<VerifyFailure>,
) {
    if let Some(allowed) = allow {
        let cap_flags = 1i64 | (i64::from(effects_to_mask(allowed)) << 1);
        let fn_mask = effects_to_mask(&raw_fn.effects);
        match check_module_caps_self_hosted(cap_flags, fn_mask) {
            Ok(0) => {}
            Ok(bad_mask) => {
                for eff in mask_to_effects(bad_mask) {
                    failures.push(dep_fail(format!(
                        "capability attenuation violation: '{qname}' requires '{eff}', which is not permitted by dependency '{plate_name}' (allow: {})",
                        format_effects(allowed)
                    )));
                }
            }
            Err(e) => failures.push(dep_fail(format!(
                "self-hosted plate_linker.wasm cap check failed: {e}"
            ))),
        }
    }
}

fn import_member_types(
    ns: &str,
    dep_mod: &Module,
    imported_structs: &mut BTreeMap<String, StructDef>,
    imported_enums: &mut BTreeMap<String, EnumDef>,
) -> BTreeMap<String, String> {
    let mut type_map: BTreeMap<String, String> = dep_mod
        .structs
        .iter()
        .map(|s| (s.name.clone(), mangle_struct_name(ns, &s.name)))
        .collect();
    for en in &dep_mod.enums {
        type_map.insert(en.name.clone(), mangle_struct_name(ns, &en.name));
    }
    for st in &dep_mod.structs {
        let mangled = type_map[&st.name].clone();
        imported_structs
            .entry(mangled.clone())
            .or_insert_with(|| StructDef {
                name: mangled,
                fields: st
                    .fields
                    .iter()
                    .map(|f| FieldDef {
                        name: f.name.clone(),
                        ty: rewrite_type(&f.ty, &type_map),
                    })
                    .collect(),
                span: st.span,
            });
    }
    for en in &dep_mod.enums {
        let mangled = type_map[&en.name].clone();
        imported_enums
            .entry(mangled.clone())
            .or_insert_with(|| EnumDef {
                name: mangled,
                variants: en
                    .variants
                    .iter()
                    .map(|v| VariantDef {
                        name: v.name.clone(),
                        fields: v
                            .fields
                            .iter()
                            .map(|t| rewrite_type(t, &type_map))
                            .collect(),
                    })
                    .collect(),
                span: en.span,
            });
    }
    type_map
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
