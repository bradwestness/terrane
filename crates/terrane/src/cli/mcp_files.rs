//! File-backed MCP compiler-oracle tools (`terrane_prove_fn`, `terrane_verify_file`)
//! enabling fast single-function proofs and spec verification without inlining large
//! `.trn` files into JSON-RPC payloads.

use serde_json::Value;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::smt::{Z3Config, prove_smt_bundle, prove_smt_bundle_subset};
use terrane::spec::{
    VerifyConfig, parse_spec, resolve_spec_module_path, verify_module_against_spec,
};
use terrane::wasm::{
    BOOTSTRAP_CHECKER_WASM, BOOTSTRAP_LEXER_WASM, BOOTSTRAP_PARSER_WASM, BOOTSTRAP_VCGEN_WASM,
    SmtMode, check_module_with_wasm, generate_vcs_with_wasm_mode, parse_module,
};

/// Proves a `.trn` file on disk, optionally restricted to a single function (`function`)
/// or list of functions (`functions`).
pub(crate) fn tool_prove_fn(args: &Value) -> Result<Value, String> {
    let path_str = args
        .get("path")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument 'path'".to_owned())?;
    let path = Path::new(path_str);
    let source = fs::read_to_string(path)
        .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
    let binary = optional_str_arg(args, "z3", "z3")?.to_owned();
    let smt_mode = optional_smt_mode_arg(args)?.unwrap_or(SmtMode::Int);
    let use_cache = !args
        .get("no_cache")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    let check = check_module_with_wasm(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_CHECKER_WASM,
        &source,
    )
    .map_err(|e| e.to_string())?;
    if !check.ok {
        let details = serde_json::to_string(&check).map_err(|e| e.to_string())?;
        return Err(format!(
            "module failed static check; cannot prove: {details}"
        ));
    }

    let vcs = generate_vcs_with_wasm_mode(
        BOOTSTRAP_LEXER_WASM,
        BOOTSTRAP_PARSER_WASM,
        BOOTSTRAP_VCGEN_WASM,
        &source,
        smt_mode,
    )
    .map_err(|e| e.to_string())?;
    let mod_name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module");
    let cfg = Z3Config {
        binary,
        use_cache,
        ..Z3Config::default()
    };

    let targets = parse_fn_targets(args)?;
    let report = if targets.is_empty() {
        prove_smt_bundle(mod_name, &vcs.smt_bundle, &cfg).map_err(|e| e.to_string())?
    } else {
        prove_smt_bundle_subset(mod_name, &vcs.smt_bundle, Some(&targets), &cfg)
            .map_err(|e| e.to_string())?
    };
    serde_json::to_value(report).map_err(|e| e.to_string())
}

/// Verifies a `.trn.md` spec file on disk (auto-resolving `<dir>/.trn/<stem>.trn` when
/// `module_path` is omitted) with Plate dependency linking.
pub(crate) fn tool_verify_file(args: &Value) -> Result<Value, String> {
    let spec_str = args
        .get("spec_path")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string argument 'spec_path'".to_owned())?;
    let spec_path = Path::new(spec_str);
    let mod_path = match args.get("module_path") {
        None | Some(Value::Null) => resolve_spec_module_path(spec_path),
        Some(v) => PathBuf::from(
            v.as_str()
                .ok_or_else(|| "argument 'module_path' must be a string".to_owned())?,
        ),
    };
    let binary = optional_str_arg(args, "z3", "z3")?.to_owned();
    let property_seed = optional_u64_arg(args, "seed", VerifyConfig::default().property_seed)?;
    let smt_mode = optional_smt_mode_arg(args)?;

    let spec_src = fs::read_to_string(spec_path)
        .map_err(|e| format!("failed to read '{}': {e}", spec_path.display()))?;
    let mod_src = fs::read_to_string(&mod_path)
        .map_err(|e| format!("failed to read '{}': {e}", mod_path.display()))?;
    let spec = parse_spec(&spec_src).map_err(|e| e.to_string())?;
    let module = parse_module(&mod_src).map_err(|e| e.to_string())?;

    let mut cfg = VerifyConfig {
        z3: Z3Config {
            binary,
            ..Z3Config::default()
        },
        property_seed,
        smt_mode,
        ..VerifyConfig::default()
    };
    if let Some(parent) = spec_path.parent()
        && !parent.as_os_str().is_empty()
    {
        cfg.plate_search_roots.push(parent.to_path_buf());
    }

    let report = verify_module_against_spec(&spec, &module, &cfg);
    serde_json::to_value(report).map_err(|e| e.to_string())
}

fn parse_fn_targets(args: &Value) -> Result<BTreeSet<String>, String> {
    let mut targets = BTreeSet::new();
    if let Some(single) = args.get("function")
        && !single.is_null()
    {
        let name = single
            .as_str()
            .ok_or_else(|| "argument 'function' must be a string".to_owned())?;
        targets.insert(name.to_owned());
    }
    if let Some(list) = args.get("functions")
        && !list.is_null()
    {
        let arr = list
            .as_array()
            .ok_or_else(|| "argument 'functions' must be an array of strings".to_owned())?;
        for (i, item) in arr.iter().enumerate() {
            let name = item
                .as_str()
                .ok_or_else(|| format!("argument 'functions[{i}]' must be a string"))?;
            targets.insert(name.to_owned());
        }
    }
    Ok(targets)
}

fn optional_smt_mode_arg(args: &Value) -> Result<Option<SmtMode>, String> {
    match args.get("smt_mode") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_str()
            .ok_or_else(|| "argument 'smt_mode' must be a string".to_owned())?
            .parse::<SmtMode>()
            .map(Some),
    }
}

fn optional_str_arg<'a>(args: &'a Value, key: &str, default: &'a str) -> Result<&'a str, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_str()
            .ok_or_else(|| format!("argument '{key}' must be a string")),
    }
}

fn optional_u64_arg(args: &Value, key: &str, default: u64) -> Result<u64, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(v) => v
            .as_u64()
            .ok_or_else(|| format!("argument '{key}' must be a non-negative integer (u64)")),
    }
}
