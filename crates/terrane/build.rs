//! Build script generating the zero-drift embedded `plates/std/**/*.trn.v.md` fallback table
//! used by `terrane std list` and MCP `terrane_std_catalog` when invoked outside a Terrane
//! workspace containing `plates/std/`.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn collect_specs(root: &Path, cur: &Path, out: &mut Vec<(String, PathBuf)>) {
    println!("cargo:rerun-if-changed={}", cur.display());
    let Ok(entries) = fs::read_dir(cur) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if matches!(
                path.file_name().and_then(|n| n.to_str()),
                Some(".trn" | "tests")
            ) {
                continue;
            }
            collect_specs(root, &path, out);
        } else if path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".trn.v.md"))
        {
            println!("cargo:rerun-if-changed={}", path.display());
            if let Ok(rel) = path.strip_prefix(root) {
                let rel_posix = rel.to_string_lossy().replace('\\', "/");
                out.push((rel_posix, path));
            }
        }
    }
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let std_root = manifest_dir
        .join("../../plates/std")
        .canonicalize()
        .unwrap_or_else(|_| manifest_dir.join("../../plates/std"));

    let mut specs = Vec::new();
    if std_root.is_dir() {
        collect_specs(&std_root, &std_root, &mut specs);
    }
    specs.sort_by(|a, b| a.0.cmp(&b.0));

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out_dir.join("embedded_std_specs.rs");
    let mut f = fs::File::create(&dest).expect("create embedded_std_specs.rs");
    writeln!(
        f,
        "/// Embedded `plates/std/**/*.trn.v.md` fallback table generated at build time."
    )
    .expect("write doc");
    writeln!(f, "pub const EMBEDDED_STD_SPECS: &[(&str, &str)] = &[").expect("write header");
    for (rel, abs) in &specs {
        let abs_str = abs.to_string_lossy().replace('\\', "/");
        writeln!(f, "    ({rel:?}, include_str!({abs_str:?})),").expect("write entry");
    }
    writeln!(f, "];").expect("write footer");
}
