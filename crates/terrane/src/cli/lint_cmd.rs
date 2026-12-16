//! Portable `VerifiedMark` spec linter (`terrane lint [path...] [--profile core|wasm] [--json]`),
//! powered directly by Terrane's zero-import `compiler/bootstrap/spec_parser.wasm`.

use anyhow::{Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use terrane::wasm::lint_markdown_spec_self_hosted;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LintProfile {
    Core,
    Wasm,
}

impl LintProfile {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::Wasm => "wasm",
        }
    }

    pub(crate) const fn is_core_only(self) -> bool {
        matches!(self, Self::Core)
    }
}

/// Lints one or more `VerifiedMark` spec files or directories via `spec_parser.wasm`.
pub(crate) fn cmd_lint(paths: &[PathBuf], profile: LintProfile, json: bool) -> Result<()> {
    let targets = collect_lint_targets(paths)?;
    let core_only = profile.is_core_only();
    let mut diagnostics = Vec::new();
    let mut passed = 0usize;

    for file in &targets {
        let raw = fs::read_to_string(file)
            .with_context(|| format!("failed to read spec '{}'", file.display()))?;
        match lint_markdown_spec_self_hosted(&raw, core_only)
            .with_context(|| format!("spec_parser.wasm failed on '{}'", file.display()))?
        {
            Ok(_) => passed += 1,
            Err(err) => {
                diagnostics.push(serde_json::json!({
                    "file": file.display().to_string(),
                    "line": err.line,
                    "code": err.code,
                    "message": err.describe(),
                }));
            }
        }
    }

    let ok = diagnostics.is_empty();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "profile": profile.as_str(),
                "checked": targets.len(),
                "passed": passed,
                "failed": diagnostics.len(),
                "ok": ok,
                "diagnostics": diagnostics,
            }))?
        );
    } else if ok {
        println!(
            "lint ok: {} spec(s) conform to VerifiedMark ({})",
            targets.len(),
            profile.as_str()
        );
    } else {
        for d in &diagnostics {
            eprintln!(
                "lint error: {}:{}: [E{}] {}",
                d["file"].as_str().unwrap_or(""),
                d["line"].as_u64().unwrap_or(1),
                d["code"].as_i64().unwrap_or(0),
                d["message"].as_str().unwrap_or("spec parse error")
            );
        }
        eprintln!(
            "lint failed: {}/{} spec(s) failed VerifiedMark ({}) checks",
            diagnostics.len(),
            targets.len(),
            profile.as_str()
        );
    }

    if !ok {
        std::process::exit(1);
    }
    Ok(())
}

fn collect_lint_targets(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let roots: Vec<PathBuf> = if paths.is_empty() {
        vec![PathBuf::from("plates")]
    } else {
        paths.to_vec()
    };
    let mut out = Vec::new();
    for root in roots {
        if root.is_file() {
            out.push(root);
            continue;
        }
        if !root.is_dir() {
            anyhow::bail!("lint target '{}' does not exist", root.display());
        }
        let mut trn_md = Vec::new();
        let mut any_md = Vec::new();
        walk_md_dir(&root, &mut trn_md, &mut any_md)?;
        if trn_md.is_empty() {
            out.extend(any_md);
        } else {
            out.extend(trn_md);
        }
    }
    out.sort();
    out.dedup();
    if out.is_empty() {
        anyhow::bail!("no VerifiedMark Markdown files found under target path(s)");
    }
    Ok(out)
}

fn walk_md_dir(dir: &Path, trn_md: &mut Vec<PathBuf>, any_md: &mut Vec<PathBuf>) -> Result<()> {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .with_context(|| format!("failed to read directory '{}'", dir.display()))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            let hidden = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            if !hidden {
                walk_md_dir(&p, trn_md, any_md)?;
            }
        } else if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
            if name.ends_with(".trn.md") {
                trn_md.push(p);
            } else if Path::new(name)
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            {
                any_md.push(p);
            }
        }
    }
    Ok(())
}
