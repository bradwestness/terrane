//! Compile-time dependency injection (`## Interface` + `## Bindings`):
//! discovers interface dependencies across the transitive dependency graph, invokes
//! [`crate::spec::binding_proof::verify_binding_subtyping`], and synthesizes zero-overhead
//! read-only VFS overlays for `cli.wasm::link_module`.

use crate::ir::{Effect, format_module};
use crate::smt::Z3Config;
use crate::spec::ast::{DepSpec, Spec};
use crate::spec::binding_proof::{BindingTarget, verify_binding_subtyping};
use crate::spec::parse_spec;
use crate::spec::plate::{PLATE_FILENAME, parse_plate_manifest, resolve_spec_module_path};
use crate::spec::policy::apply_ancestor_plate_ceilings;
use crate::spec::verify::VerifyFailure;
use crate::wasm::parse_module;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};

struct BindResolver<'a> {
    primary_bindings: &'a BTreeMap<String, String>,
    fallback_bindings: BTreeMap<String, String>,
    unique_roots: &'a [PathBuf],
    z3: &'a Z3Config,
    bound_ifaces: BTreeSet<String>,
    overlays: BTreeMap<String, Vec<u8>>,
    queue: VecDeque<String>,
    referenced_sources: Vec<String>,
    failures: Vec<VerifyFailure>,
}

/// Resolves all `## Interface` dependencies transitively reachable from `spec`, verifies every
/// bound implementation for behavioral subtyping, and synthesizes read-only VFS overlay entries
/// for `cli.wasm::link_module`.
pub(crate) fn prepare_interface_overlays(
    spec: &Spec,
    consumer_src: &str,
    unique_roots: &[PathBuf],
    z3: &Z3Config,
) -> Result<BTreeMap<String, Vec<u8>>, Vec<VerifyFailure>> {
    let mut ctx = BindResolver {
        primary_bindings: &spec.bindings,
        fallback_bindings: BTreeMap::new(),
        unique_roots,
        z3,
        bound_ifaces: BTreeSet::new(),
        overlays: BTreeMap::new(),
        queue: spec.deps.iter().map(|d| d.plate.clone()).collect(),
        referenced_sources: vec![consumer_src.to_owned()],
        failures: Vec::new(),
    };
    let mut visited: BTreeSet<String> = BTreeSet::new();

    while let Some(dep_name) = ctx.queue.pop_front() {
        if !visited.insert(dep_name.clone()) {
            continue;
        }
        if let Some((root_idx, spec_path)) = find_single_module_spec(&dep_name, unique_roots) {
            ctx.inspect_single_dep(&dep_name, &spec_path, root_idx);
        } else if let Some((root_idx, plate_dir)) = find_dir_plate(&dep_name, unique_roots) {
            ctx.inspect_dir_plate(&plate_dir, root_idx);
        }
    }

    // Eagerly validate any explicitly declared `## Bindings` entry not already checked above.
    for (iface_ns, target_ns) in &spec.bindings {
        if ctx.bound_ifaces.contains(iface_ns) {
            continue;
        }
        if let Some((root_idx, spec_path)) = find_single_module_spec(iface_ns, unique_roots)
            && let Ok(iface_raw) = fs::read_to_string(&spec_path)
            && let Ok(iface_spec) = parse_spec(&iface_raw)
        {
            if !iface_spec.is_interface {
                ctx.failures.push(fail(
                    "dependencies",
                    format!("binding target '{iface_ns}' is not a '## Interface' spec"),
                ));
                continue;
            }
            ctx.bind_interface(
                iface_ns,
                &spec_path,
                &iface_raw,
                &iface_spec,
                root_idx,
                target_ns,
            );
        }
    }

    if ctx.failures.is_empty() {
        Ok(ctx.overlays)
    } else {
        Err(ctx.failures)
    }
}

impl BindResolver<'_> {
    fn inspect_single_dep(&mut self, dep_name: &str, spec_path: &Path, root_idx: usize) {
        let Ok(raw) = fs::read_to_string(spec_path) else {
            return;
        };
        let Ok(dep_spec) = parse_spec(&raw) else {
            return;
        };
        collect_ancestor_bindings(spec_path, &mut self.fallback_bindings);

        if !dep_spec.is_interface {
            for d in &dep_spec.deps {
                self.queue.push_back(d.plate.clone());
            }
            return;
        }
        if resolve_spec_module_path(spec_path).is_file() {
            self.failures.push(fail(
                "interface",
                format!(
                    "interface spec '{dep_name}' must not have a companion .trn implementation"
                ),
            ));
            return;
        }
        let Some(target_ns) = self
            .primary_bindings
            .get(dep_name)
            .or_else(|| self.fallback_bindings.get(dep_name))
            .cloned()
        else {
            self.failures.push(fail(
                "dependencies",
                format!(
                    "unbound interface '{dep_name}'; add '- `{dep_name}` = `<impl>`' under '## Bindings' in '_plate.trn.v.md' or this spec"
                ),
            ));
            return;
        };
        self.bound_ifaces.insert(dep_name.to_owned());
        self.bind_interface(dep_name, spec_path, &raw, &dep_spec, root_idx, &target_ns);
    }

    fn inspect_dir_plate(&mut self, plate_dir: &Path, root_idx: usize) {
        let manifest_path = plate_dir.join(PLATE_FILENAME);
        if manifest_path.is_file()
            && let Ok(raw) = fs::read_to_string(&manifest_path)
            && let Ok(manifest) = parse_plate_manifest(&raw)
        {
            for (k, v) in manifest.bindings {
                self.fallback_bindings.entry(k).or_insert(v);
            }
            for inc in manifest.includes {
                self.queue.push_back(inc);
            }
        }
        let Ok(entries) = fs::read_dir(plate_dir) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
        paths.sort();
        for p in paths {
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if p.is_file()
                && name.ends_with(".trn.v.md")
                && name != PLATE_FILENAME
                && let Ok(raw) = fs::read_to_string(&p)
                && let Ok(mspec) = parse_spec(&raw)
            {
                if mspec.is_interface {
                    self.handle_plate_interface(&mspec, &p, &raw, root_idx);
                    continue;
                }
                if let Ok(mod_raw) = fs::read_to_string(resolve_spec_module_path(&p)) {
                    self.referenced_sources.push(mod_raw);
                }
                for d in &mspec.deps {
                    self.queue.push_back(d.plate.clone());
                }
            }
        }
    }

    fn handle_plate_interface(
        &mut self,
        iface_spec: &Spec,
        spec_path: &Path,
        raw: &str,
        root_idx: usize,
    ) {
        let iface_ns = iface_spec.name.as_str();
        if resolve_spec_module_path(spec_path).is_file() {
            self.failures.push(fail(
                "interface",
                format!(
                    "interface spec '{iface_ns}' must not have a companion .trn implementation"
                ),
            ));
            return;
        }
        let bound_target = self
            .primary_bindings
            .get(iface_ns)
            .or_else(|| self.fallback_bindings.get(iface_ns))
            .cloned();
        let needle = format!("{iface_ns}::");
        let is_referenced = self.referenced_sources.iter().any(|s| s.contains(&needle));
        if let Some(target_ns) = bound_target {
            if self.bound_ifaces.insert(iface_ns.to_owned()) {
                self.bind_interface(iface_ns, spec_path, raw, iface_spec, root_idx, &target_ns);
            }
        } else if is_referenced {
            self.failures.push(fail(
                "dependencies",
                format!(
                    "unbound interface '{iface_ns}'; add '- `{iface_ns}` = `<impl>`' under '## Bindings' in '_plate.trn.v.md' or this spec"
                ),
            ));
        }
    }

    fn bind_interface(
        &mut self,
        iface_ns: &str,
        iface_spec_path: &Path,
        iface_raw: &str,
        iface_spec: &Spec,
        iface_root_idx: usize,
        target_ns: &str,
    ) {
        let Some((_, target_spec_path)) = find_single_module_spec(target_ns, self.unique_roots)
        else {
            self.failures.push(fail(
                "dependencies",
                format!(
                    "binding '{iface_ns}' = '{target_ns}' failed: target spec '{target_ns}.trn.v.md' not found"
                ),
            ));
            return;
        };
        let Ok(target_spec_raw) = fs::read_to_string(&target_spec_path) else {
            self.failures.push(fail(
                "dependencies",
                format!("failed to read bound spec '{}'", target_spec_path.display()),
            ));
            return;
        };
        let target_spec = match parse_spec(&target_spec_raw) {
            Ok(s) => s,
            Err(e) => {
                self.failures.push(fail(
                    "dependencies",
                    format!("failed to parse bound spec '{target_ns}': {e}"),
                ));
                return;
            }
        };
        if target_spec.is_interface {
            self.failures.push(fail(
                "dependencies",
                format!(
                    "binding '{iface_ns}' = '{target_ns}' failed: '{target_ns}' is itself an interface, not an implementation"
                ),
            ));
            return;
        }
        let target_mod_path = resolve_spec_module_path(&target_spec_path);
        let Ok(target_mod_raw) = fs::read_to_string(&target_mod_path) else {
            self.failures.push(fail(
                "dependencies",
                format!(
                    "binding '{iface_ns}' = '{target_ns}' missing implementation '{}'",
                    target_mod_path.display()
                ),
            ));
            return;
        };
        let target_mod = match parse_module(&target_mod_raw) {
            Ok(m) => m,
            Err(e) => {
                self.failures.push(fail(
                    "check",
                    format!("failed to parse bound module '{target_ns}': {e}"),
                ));
                return;
            }
        };

        let (iface_eff, iface_viols) = apply_ancestor_plate_ceilings(iface_spec_path, iface_spec);
        let (target_eff, target_viols) =
            apply_ancestor_plate_ceilings(&target_spec_path, &target_spec);
        if !iface_viols.is_empty() || !target_viols.is_empty() {
            self.failures.extend(iface_viols);
            self.failures.extend(target_viols);
            return;
        }

        let target = BindingTarget {
            iface_spec: &iface_eff,
            iface_raw,
            target_spec: &target_eff,
            target_spec_raw: &target_spec_raw,
            target_mod: &target_mod,
            target_mod_raw: &target_mod_raw,
        };
        if !verify_binding_subtyping(&target, self.unique_roots, self.z3, &mut self.failures) {
            return;
        }

        let prefix = if self.unique_roots.len() > 1 {
            format!("r{iface_root_idx}/")
        } else {
            String::new()
        };
        let spec_key = format!("{prefix}{iface_ns}.trn.v.md");
        let trn_key = format!("{prefix}{}", interface_trn_rel(iface_ns));

        let overlay_spec_src = synthesize_overlay_spec(iface_raw, &target_eff.deps);
        let mut renamed_mod = target_mod;
        iface_ns.clone_into(&mut renamed_mod.name);

        self.overlays
            .insert(spec_key, overlay_spec_src.into_bytes());
        self.overlays
            .insert(trn_key, format_module(&renamed_mod).into_bytes());

        for d in &target_eff.deps {
            self.queue.push_back(d.plate.clone());
        }
    }
}

fn synthesize_overlay_spec(iface_raw: &str, target_deps: &[DepSpec]) -> String {
    let mut out = String::with_capacity(iface_raw.len() + 128);
    let mut inserted_deps = target_deps.is_empty();
    for line in iface_raw.lines() {
        if line.trim() == "## Interface" {
            if !inserted_deps {
                out.push_str("## Dependencies\n");
                for d in target_deps {
                    out.push_str(&format_dep_line(d));
                    out.push('\n');
                }
                out.push('\n');
                inserted_deps = true;
            }
            out.push_str("## Behavior\n");
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn format_dep_line(dep: &DepSpec) -> String {
    let mut line = format!("- `{}`", dep.plate);
    let mut extras = Vec::new();
    if let Some(h) = &dep.hash {
        extras.push(format!("blake3:{h}"));
    }
    if let Some(allow) = &dep.allow {
        if allow.is_empty() {
            extras.push("allow: `pure`".to_owned());
        } else {
            let names: Vec<String> = allow.iter().map(Effect::to_string).collect();
            extras.push(format!("allow: `{}`", names.join(", ")));
        }
    }
    if !extras.is_empty() {
        line.push_str(" (");
        line.push_str(&extras.join(", "));
        line.push(')');
    }
    line
}

fn interface_trn_rel(iface_ns: &str) -> String {
    match iface_ns.rsplit_once('/') {
        Some((dir, stem)) => format!("{dir}/.trn/{stem}.trn"),
        None => format!(".trn/{iface_ns}.trn"),
    }
}

fn find_single_module_spec(ns: &str, unique_roots: &[PathBuf]) -> Option<(usize, PathBuf)> {
    let rel = format!("{ns}.trn.v.md");
    for (idx, root) in unique_roots.iter().enumerate() {
        let cand = root.join(&rel);
        if cand.is_file() {
            return Some((idx, cand));
        }
    }
    None
}

fn find_dir_plate(ns: &str, unique_roots: &[PathBuf]) -> Option<(usize, PathBuf)> {
    for (idx, root) in unique_roots.iter().enumerate() {
        let dir = root.join(ns);
        if dir.is_dir() {
            return Some((idx, dir));
        }
        let root_manifest = root.join(PLATE_FILENAME);
        if root_manifest.is_file()
            && let Ok(raw) = fs::read_to_string(&root_manifest)
            && let Ok(m) = parse_plate_manifest(&raw)
            && m.name == ns
        {
            return Some((idx, root.clone()));
        }
    }
    None
}

/// Collects ancestor `_plate.trn.v.md` `## Bindings` (innermost first, without overwriting keys
/// already present in `out`).
pub(crate) fn collect_ancestor_bindings(spec_path: &Path, out: &mut BTreeMap<String, String>) {
    let Some(start_dir) = spec_path.parent() else {
        return;
    };
    let mut cur = Some(start_dir);
    while let Some(dir) = cur {
        let manifest_path = dir.join(PLATE_FILENAME);
        if manifest_path.is_file()
            && let Ok(raw) = fs::read_to_string(&manifest_path)
            && let Ok(m) = parse_plate_manifest(&raw)
        {
            for (k, v) in m.bindings {
                out.entry(k).or_insert(v);
            }
        }
        cur = dir.parent();
        if cur.is_some_and(|p| p.as_os_str().is_empty()) {
            break;
        }
    }
}

fn fail(stage: &str, message: String) -> VerifyFailure {
    VerifyFailure {
        stage: stage.to_owned(),
        message,
        witness: None,
    }
}
