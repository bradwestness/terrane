//! Discovery and entrypoint resolution for executable standalone Plates
//! (`main.trn.md` convention or explicit `## Entrypoint` in `_plate.trn.md`).

use crate::spec::plate::{
    MAIN_FUNCTION_NAME, MAIN_SPEC_FILENAME, PLATE_FILENAME, PlateEntrypoint, PlateMember,
    TRN_DIR_NAME, load_plate, parse_plate_manifest,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Resolves an explicit `## Entrypoint` or convention `main.trn.md` (`main` export) for a Plate.
pub(crate) fn resolve_plate_entrypoint(
    plate_name: &str,
    plate_dir: &Path,
    explicit: Option<&PlateEntrypoint>,
    members: &BTreeMap<String, PlateMember>,
) -> Result<Option<PlateEntrypoint>, String> {
    if let Some(entry) = explicit {
        let member = members
            .get(&entry.module)
            .or_else(|| members.get(&format!("{plate_name}/{}", entry.module)))
            .ok_or_else(|| {
                format!(
                    "plate '{plate_name}' entrypoint module '{}' not found among plate members",
                    entry.module
                )
            })?;
        if !member.spec.exports.iter().any(|e| e.name == entry.function) {
            return Err(format!(
                "plate '{plate_name}' entrypoint '{}' is not exported by '{}'",
                entry.function,
                member.spec_path.display()
            ));
        }
        return Ok(Some(PlateEntrypoint {
            module: member.namespace.clone(),
            function: entry.function.clone(),
        }));
    }

    let main_spec = plate_dir.join(MAIN_SPEC_FILENAME);
    for member in members.values() {
        if member.spec_path == main_spec
            && member
                .spec
                .exports
                .iter()
                .any(|e| e.name == MAIN_FUNCTION_NAME)
        {
            return Ok(Some(PlateEntrypoint {
                module: member.namespace.clone(),
                function: MAIN_FUNCTION_NAME.to_owned(),
            }));
        }
    }
    Ok(None)
}

/// Resolves an optional CLI Plate target (name, directory path, or `None` for auto-detection)
/// into `(plate_name, plates_root)` for both multi-Plate workspaces and single-Plate root repos.
pub fn resolve_plate_target(
    target: Option<&Path>,
    default_plates_dir: &Path,
) -> Result<(String, PathBuf), String> {
    if let Some(raw) = target {
        return resolve_explicit_target(raw, default_plates_dir);
    }

    let root_manifest = Path::new(PLATE_FILENAME);
    if root_manifest.is_file() {
        let raw = fs::read_to_string(root_manifest)
            .map_err(|e| format!("failed to read '{PLATE_FILENAME}': {e}"))?;
        let manifest = parse_plate_manifest(&raw)
            .map_err(|e| format!("failed to parse '{PLATE_FILENAME}': {e}"))?;
        return Ok((manifest.name, PathBuf::from(".")));
    }

    if default_plates_dir.is_dir() {
        let executables = discover_executable_plates(default_plates_dir)?;
        if executables.len() == 1 {
            return Ok((executables[0].clone(), default_plates_dir.to_path_buf()));
        }
        if executables.len() > 1 {
            return Err(format!(
                "multiple executable plates found under '{}': {}; specify one explicitly",
                default_plates_dir.display(),
                executables.join(", ")
            ));
        }
    }

    Err(format!(
        "no executable plate found in '.' or '{}'; add 'main.trn.md' exporting 'main' or declare '## Entrypoint' in '_plate.trn.md'",
        default_plates_dir.display()
    ))
}

fn resolve_explicit_target(
    raw: &Path,
    default_plates_dir: &Path,
) -> Result<(String, PathBuf), String> {
    if raw.is_dir() {
        let manifest_path = raw.join(PLATE_FILENAME);
        if manifest_path.is_file() {
            let text = fs::read_to_string(&manifest_path)
                .map_err(|e| format!("failed to read '{}': {e}", manifest_path.display()))?;
            let manifest = parse_plate_manifest(&text)
                .map_err(|e| format!("failed to parse '{}': {e}", manifest_path.display()))?;
            if let Some(root) = strip_plate_suffix(raw, &manifest.name) {
                return Ok((manifest.name, root));
            }
            return Ok((manifest.name, raw.to_path_buf()));
        }
        if let Ok(rel) = raw.strip_prefix(default_plates_dir) {
            let name = rel.to_string_lossy().replace('\\', "/");
            if !name.is_empty() {
                return Ok((name, default_plates_dir.to_path_buf()));
            }
        }
        if let (Some(parent), Some(leaf)) = (raw.parent(), raw.file_name().and_then(|n| n.to_str()))
        {
            let root = if parent.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                parent.to_path_buf()
            };
            return Ok((leaf.to_owned(), root));
        }
    }

    let plate_name = raw.to_string_lossy().replace('\\', "/");
    if default_plates_dir.join(&plate_name).is_dir() {
        return Ok((plate_name, default_plates_dir.to_path_buf()));
    }
    let root_manifest = Path::new(PLATE_FILENAME);
    if root_manifest.is_file()
        && let Ok(text) = fs::read_to_string(root_manifest)
        && let Ok(m) = parse_plate_manifest(&text)
        && m.name == plate_name
    {
        return Ok((plate_name, PathBuf::from(".")));
    }

    Err(format!(
        "plate '{}' not found (checked '{}' and '{}/{}')",
        raw.display(),
        raw.display(),
        default_plates_dir.display(),
        plate_name
    ))
}

fn strip_plate_suffix(dir: &Path, plate_name: &str) -> Option<PathBuf> {
    let segs: Vec<&str> = plate_name.split('/').collect();
    let mut cur = dir;
    for seg in segs.iter().rev() {
        if cur.file_name().and_then(|n| n.to_str()) != Some(*seg) {
            return None;
        }
        cur = cur.parent()?;
    }
    if cur.as_os_str().is_empty() {
        Some(PathBuf::from("."))
    } else {
        Some(cur.to_path_buf())
    }
}

fn discover_executable_plates(root: &Path) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    collect_executable_plate_names(root, root, &mut found)?;
    found.sort();
    Ok(found)
}

fn collect_executable_plate_names(
    root: &Path,
    dir: &Path,
    out: &mut Vec<String>,
) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("failed to read '{}': {e}", dir.display()))?;
    for entry in entries {
        let path = entry
            .map_err(|e| format!("dir entry error in '{}': {e}", dir.display()))?
            .path();
        if !path.is_dir() || path.file_name().and_then(|n| n.to_str()) == Some(TRN_DIR_NAME) {
            continue;
        }
        if let Ok(rel) = path.strip_prefix(root) {
            let name = rel.to_string_lossy().replace('\\', "/");
            if let Ok(plate) = load_plate(&name, root)
                && plate.entrypoint.is_some()
            {
                out.push(name);
            }
        }
        collect_executable_plate_names(root, &path, out)?;
    }
    Ok(())
}

/// Reads a `.trn` module file and, when it lives inside a Plate's `.trn/` folder alongside a
/// sibling `<name>.trn.md` spec declaring `## Dependencies`, resolves and tree-shakes those Plate
/// dependencies into a self-contained formatted Terrane module source string.
///
/// For standalone `.trn` files or modules whose sibling spec has no `## Dependencies`, returns
/// the raw file text unchanged.
pub fn resolve_linked_trn_source(trn_path: &Path) -> Result<String, String> {
    let raw = fs::read_to_string(trn_path)
        .map_err(|e| format!("failed to read '{}': {e}", trn_path.display()))?;
    let Some(trn_dir) = trn_path.parent() else {
        return Ok(raw);
    };
    if trn_dir.file_name().and_then(|n| n.to_str()) != Some(TRN_DIR_NAME) {
        return Ok(raw);
    }
    let Some(plate_dir) = trn_dir.parent() else {
        return Ok(raw);
    };
    let Some(stem) = trn_path.file_stem().and_then(|s| s.to_str()) else {
        return Ok(raw);
    };
    let spec_path = plate_dir.join(format!("{stem}.trn.md"));
    if !spec_path.is_file() {
        return Ok(raw);
    }
    let spec_src = fs::read_to_string(&spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let spec = crate::spec::parse_spec(&spec_src)
        .map_err(|e| format!("failed to parse '{}': {e}", spec_path.display()))?;
    if spec.deps.is_empty() {
        return Ok(raw);
    }

    let mut roots: Vec<PathBuf> = Vec::new();
    let mut anc = plate_dir.parent();
    while let Some(dir) = anc {
        if !dir.as_os_str().is_empty() {
            roots.push(dir.to_path_buf());
        }
        if dir.file_name().and_then(|n| n.to_str()) == Some("plates") {
            break;
        }
        anc = dir.parent();
    }
    if roots.is_empty() {
        roots.push(PathBuf::from("plates"));
    }

    let module = crate::wasm::parse_module(&raw)
        .map_err(|e| format!("failed to parse '{}': {e}", trn_path.display()))?;
    let linked = crate::spec::resolve_and_link(&spec, &module, &roots).map_err(|fails| {
        let msgs: Vec<String> = fails.into_iter().map(|f| f.message).collect();
        format!(
            "dependency linking failed for '{}': {}",
            trn_path.display(),
            msgs.join("; ")
        )
    })?;
    Ok(crate::ir::format_module(&linked.module))
}
