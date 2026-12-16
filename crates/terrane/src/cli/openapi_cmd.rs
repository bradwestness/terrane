//! CLI handler for `terrane openapi [target] [-o <path>]`.
//!
//! Resolves either a standalone `.trn.v.md` spec file or an HTTP API Plate declaring `## Routes`,
//! composes ancestor `_plate.trn.v.md` capability and limit ceilings into `spec_parser.wasm`'s
//! header words, and invokes self-hosted `doc_emit.wasm::emit_openapi_json` to emit a validated,
//! pretty-printed `OpenAPI` 3.1.0 + JSON Schema 2020-12 document.

use crate::cli::spec_cmd::default_plates_root;
use anyhow::{Context, Result, bail};
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{
    apply_ancestor_plate_ceilings, inspect_plate, parse_spec, resolve_plate_target,
};
use terrane::wasm::{emit_openapi_json_self_hosted, parse_markdown_spec_self_hosted};

pub(crate) fn cmd_openapi(target: Option<&Path>, out: Option<&Path>) -> Result<()> {
    let spec_path = resolve_routes_spec_path(target)?;
    let raw = fs::read_to_string(&spec_path)
        .with_context(|| format!("failed to read '{}'", spec_path.display()))?;

    let mut parsed = parse_markdown_spec_self_hosted(&raw)
        .context("self-hosted spec_parser.wasm failed")?
        .map_err(|e| anyhow::anyhow!("spec parse error at line {}: {}", e.line, e.describe()))?;

    // Compose ancestor `_plate.trn.v.md` capability & limit ceilings into header words `4..8`.
    let spec_ast = parse_spec(&raw)?;
    let (effective, _) = apply_ancestor_plate_ceilings(&spec_path, &spec_ast);
    if parsed.raw_words.len() >= 8 {
        parsed.raw_words[4] = pack_effective_cap_flags(&effective.capabilities);
        if let Some(w) = effective.budget.max_wasm_bytes {
            parsed.raw_words[5] = i64::try_from(w).unwrap_or(i64::MAX);
        }
        if let Some(a) = effective.budget.max_arena_bytes {
            parsed.raw_words[6] = i64::from(a);
        }
        if let Some(f) = effective.budget.max_fuel {
            parsed.raw_words[7] = i64::try_from(f).unwrap_or(i64::MAX);
        }
    }

    let compact = emit_openapi_json_self_hosted(raw.as_bytes(), &parsed.raw_words)?;
    if compact.is_empty() {
        bail!(
            "'{}' declares no '## Routes' section; nothing to export as OpenAPI 3.1",
            spec_path.display()
        );
    }

    let value: serde_json::Value =
        serde_json::from_str(&compact).context("doc_emit::emit_openapi_json produced bad JSON")?;
    let pretty = format!("{}\n", serde_json::to_string_pretty(&value)?);

    if let Some(out_path) = out {
        if let Some(parent) = out_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create '{}'", parent.display()))?;
        }
        fs::write(out_path, &pretty)
            .with_context(|| format!("failed to write '{}'", out_path.display()))?;
        println!(
            "openapi ok: exported OpenAPI 3.1 from '{}' -> {} ({} bytes)",
            spec_path.display(),
            out_path.display(),
            pretty.len()
        );
    } else {
        print!("{pretty}");
    }
    Ok(())
}

fn resolve_routes_spec_path(target: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = target
        && p.is_file()
    {
        return Ok(p.to_path_buf());
    }
    let default_root = default_plates_root();
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_root).map_err(anyhow::Error::msg)?;
    let plan = inspect_plate(&plate_name, &plates_root)
        .map_err(|e| anyhow::anyhow!("failed to inspect plate '{plate_name}': {e}"))?;
    let mut matches = Vec::new();
    for member in &plan.members {
        let spec_path = plates_root.join(&member.spec_rel);
        let raw = fs::read_to_string(&spec_path)
            .with_context(|| format!("failed to read '{}'", spec_path.display()))?;
        if let Ok(spec) = parse_spec(&raw)
            && !spec.routes.is_empty()
        {
            matches.push(spec_path);
        }
    }
    match matches.len() {
        0 => bail!(
            "plate '{}' contains no member module declaring '## Routes'",
            plan.name
        ),
        1 => Ok(matches.remove(0)),
        n => bail!(
            "plate '{}' has {n} modules declaring '## Routes'; pass a specific .trn.v.md file",
            plan.name
        ),
    }
}

fn pack_effective_cap_flags(caps: &terrane::spec::CapabilityPolicy) -> i64 {
    let mut allow = 0u64;
    for e in &caps.allow {
        allow |= effect_bit(*e);
    }
    let mut deny = 0u64;
    for e in &caps.deny {
        deny |= effect_bit(*e);
    }
    let flags = u64::from(caps.has_allowlist) | (allow << 1) | (deny << 17);
    i64::try_from(flags).unwrap_or(0)
}

const fn effect_bit(e: terrane::ir::Effect) -> u64 {
    match e {
        terrane::ir::Effect::Alloc => 1,
        terrane::ir::Effect::Io => 2,
        terrane::ir::Effect::Clock => 4,
        terrane::ir::Effect::Rng => 8,
        terrane::ir::Effect::Async => 16,
        terrane::ir::Effect::Fs => 32,
        terrane::ir::Effect::Http => 64,
        terrane::ir::Effect::Db => 128,
        terrane::ir::Effect::Net => 256,
        terrane::ir::Effect::Smt => 512,
        terrane::ir::Effect::Wasm => 1024,
    }
}
