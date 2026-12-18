//! CLI subcommands for inspecting, verifying, building, composing, running, serving,
//! pulling, pushing, and bootstrapping Terrane Plates and WebAssembly Components.

use crate::cli::spec_cmd::default_plates_root;
use crate::cli::{
    CliFields, DEFAULT_RUN_SEED, emit_and_write_artifact, ensure_parent_dir, print_json,
};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::spec::{
    HttpPlateServer, OciRef, ServePlateConfig, VerifyConfig, build_executable_plate,
    build_executable_plate_with_mode, default_build_output_path, inspect_plate, pull_plate_oci,
    push_plate_oci, resolve_oci_token, resolve_plate_target, run_executable_plate_with_config,
    verify_directory,
};
use terrane::wasm::{
    BOOTSTRAP_CLI_WASM, BOOTSTRAP_PASSES, RunConfig, TypedVal, WasmArg, call_cli_framed,
    compose_components, run_component_typed,
};

pub(crate) fn cmd_plate_inspect(name: &str, plates_dir: &Path, json: bool) -> Result<()> {
    let plan = inspect_plate(name, plates_dir).map_err(anyhow::Error::msg)?;
    let summary = plan.summary();
    if json {
        return print_json(&summary);
    }
    println!(
        "plate: {}\nmerkle: blake3:{}\npermissions: {}",
        summary.name,
        summary.merkle_hash,
        format_permissions(summary.allowed_effects.as_deref())
    );
    if let Some(ep) = &summary.entrypoint {
        println!("entrypoint: {ep}");
    }
    if !summary.includes.is_empty() {
        println!("includes: {}", summary.includes.join(", "));
    }
    println!("members ({}):", summary.members.len());
    for m in &plan.members {
        println!(
            "  - {}  (fns={}, mod=blake3:{})",
            m.namespace,
            m.fn_count,
            &m.module_hash[..12]
        );
    }
    Ok(())
}

pub(crate) fn cmd_plate_verify(
    name: &str,
    plates_dir: &Path,
    z3: String,
    json: bool,
) -> Result<()> {
    let plan = inspect_plate(name, plates_dir).map_err(anyhow::Error::msg)?;
    let target_dir = plan.plate_dir(plates_dir);
    let mut cfg = VerifyConfig::with_z3(z3);
    cfg.plate_search_roots = vec![plates_dir.to_path_buf()];
    let report = verify_directory(&target_dir, &target_dir, &cfg).map_err(anyhow::Error::msg)?;
    if json {
        print_json(&report)?;
    } else {
        print_verify_dir_report(1, &report, &plan.name, &plan.merkle_hash[..16]);
    }
    if !report.passed {
        bail!("plate verification failed");
    }
    Ok(())
}

fn plate_search_roots(plates_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![plates_root.to_path_buf()];
    for r in [default_plates_root()]
        .into_iter()
        .chain(VerifyConfig::default().plate_search_roots)
    {
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    roots
}

pub(crate) fn cmd_build_plate(f: &mut CliFields) -> Result<()> {
    let (target, out) = (f.opt_path(), f.path(14));
    let (component, aot, release, native, verify) =
        (f.has(31), f.has(6), f.has(29), f.has(34), f.has(7));
    let (plate_name, plates_root) = resolve_plate_target(target.as_deref(), &default_plates_root())
        .map_err(anyhow::Error::msg)?;
    let search_roots = plate_search_roots(&plates_root);
    let built =
        build_executable_plate_with_mode(&plate_name, &plates_root, &search_roots, None, !native)
            .map_err(anyhow::Error::msg)?;
    if verify {
        let mut cfg = VerifyConfig::with_z3(f.z3_bin());
        cfg.plate_search_roots = search_roots;
        if !verify_directory(&built.plate_dir, &built.plate_dir, &cfg)
            .map_err(anyhow::Error::msg)?
            .passed
        {
            bail!(
                "plate verification failed before build for '{}'",
                built.plate
            );
        }
    }
    let out_path = out.unwrap_or_else(|| {
        let p = default_build_output_path(&built, aot);
        if native { p.with_extension("") } else { p }
    });
    let src = if native {
        terrane::ir::format_module(&built.module)
    } else {
        String::new()
    };
    let (nbytes, kind) = emit_and_write_artifact(
        &out_path,
        built.wasm_bytes.clone(),
        Some(&built.module),
        &src,
        f,
    )?;
    if f.json() {
        return print_json(&json!({
            "plate": built.plate, "entrypoint": built.entrypoint.to_string(),
            "merkle_hash": built.merkle_hash, "allowed_effects": built.allowed_effects,
            "out": out_path.display().to_string(), "bytes": nbytes,
            "component": component, "aot": aot, "native": native, "release": release, "verified": verify,
        }));
    }
    let perms = format_permissions(built.allowed_effects.as_deref());
    println!(
        "build ok: {} ({}) -> {} ({nbytes} B {kind}, permissions={perms})",
        built.plate,
        built.entrypoint,
        out_path.display()
    );
    Ok(())
}

pub(crate) fn cmd_run_plate(target: Option<&Path>, f: &CliFields) -> Result<()> {
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_plates_root()).map_err(anyhow::Error::msg)?;
    let built = build_executable_plate(
        &plate_name,
        &plates_root,
        &plate_search_roots(&plates_root),
        f.list(12).last().map(String::as_str),
    )
    .map_err(anyhow::Error::msg)?;
    let res =
        run_executable_plate_with_config(&built, &f.collect_args(), &f.run_cfg(DEFAULT_RUN_SEED)?)
            .map_err(anyhow::Error::msg)?;
    if f.json() {
        print_json(&res)?;
    } else {
        print!("{}", res.stdout);
        if let Some(text) = &res.output_text {
            print!("{text}");
        } else if res.stdout.is_empty()
            && !matches!(
                res.return_value,
                TypedVal::Unit | TypedVal::I64(0) | TypedVal::I32(0)
            )
        {
            println!("{}", res.return_value);
        }
    }
    if res.exit_code != 0 {
        std::process::exit(res.exit_code);
    }
    Ok(())
}

pub(crate) fn cmd_run_component_file(file: &Path, f: &CliFields) -> Result<()> {
    let bytes = fs::read(file).with_context(|| format!("failed to read '{}'", file.display()))?;
    let typed_args: Vec<TypedVal> = f
        .collect_args()
        .iter()
        .map(|s| match s.as_str() {
            "true" => TypedVal::Bool(true),
            "false" => TypedVal::Bool(false),
            _ => s
                .parse::<i64>()
                .map_or_else(|_| TypedVal::Bytes(s.as_bytes().to_vec()), TypedVal::I64),
        })
        .collect();
    let fn_name = f.list(12).last().map_or("main", String::as_str);
    let res = run_component_typed(&bytes, fn_name, &typed_args, &f.run_cfg(DEFAULT_RUN_SEED)?)?;
    if f.json() {
        return print_json(&res);
    }
    print!("{}", res.stdout);
    println!(
        "result={}  fuel={}  io_log={:?}",
        res.return_val, res.fuel_consumed, res.io_log
    );
    Ok(())
}

pub(crate) fn cmd_compose_plate(
    consumer: &Path,
    deps: &[String],
    out: &Path,
    json: bool,
) -> Result<()> {
    let consumer_bytes = fs::read(consumer)
        .with_context(|| format!("failed to read consumer component '{}'", consumer.display()))?;
    let loaded: Vec<_> = deps
        .iter()
        .map(|raw| {
            let (a, p) = raw
                .split_once('=')
                .map(|(a, p)| (a.trim(), p.trim()))
                .filter(|(a, p)| !a.is_empty() && !p.is_empty())
                .with_context(|| {
                    format!("invalid --dep '{raw}': expected <alias>=<provider.wasm>")
                })?;
            Ok((
                a.to_owned(),
                p.to_owned(),
                fs::read(p).with_context(|| format!("failed to read provider '{p}'"))?,
            ))
        })
        .collect::<Result<_>>()?;
    let refs: Vec<_> = loaded
        .iter()
        .map(|(a, _, b)| (a.as_str(), b.as_slice()))
        .collect();
    let composed = compose_components(&consumer_bytes, &refs)
        .map_err(|e| anyhow::anyhow!("component composition failed: {e}"))?;
    ensure_parent_dir(out)?;
    fs::write(out, &composed)
        .with_context(|| format!("failed to write composed component '{}'", out.display()))?;
    let hash = blake3::hash(&composed).to_hex().to_string();
    if json {
        print_json(&json!({
            "consumer": consumer.display().to_string(),
            "providers": loaded.iter().map(|(a, p, _)| format!("{a}={p}")).collect::<Vec<_>>(),
            "out": out.display().to_string(), "bytes": composed.len(), "blake3": hash,
        }))?;
    } else {
        println!(
            "compose ok: {} + {} provider(s) -> {} ({} B, blake3:{})",
            consumer.display(),
            loaded.len(),
            out.display(),
            composed.len(),
            &hash[..16]
        );
    }
    Ok(())
}

pub(crate) fn cmd_serve(f: &mut CliFields) -> Result<()> {
    let target = f.opt_path();
    let release = f.has(29);
    let cfg = ServePlateConfig {
        host: f.str(26).unwrap_or("127.0.0.1").to_owned(),
        port: f.parse(27, "--port")?.unwrap_or(8080),
        plates_root: default_plates_root(),
        fs_root: f.path(21),
        fs_read_only: f.has(9),
        verify_before_serve: f.has(7),
        z3_binary: f.z3_bin(),
        release,
    };
    let server = HttpPlateServer::bind(target.as_deref(), &cfg)?;
    let addr = server.local_addr()?;
    println!(
        "terrane serve: '{}' (mode={}, merkle=#{}) listening on http://{addr}",
        server.plate_name(),
        if release { "release" } else { "debug" },
        &server.merkle_hash()[..16.min(server.merkle_hash().len())]
    );
    for r in server.routes() {
        println!("  {:7} {:<24} -> {}", r.method, r.path, r.handler);
    }
    server.serve_forever()
}

pub(crate) fn cmd_pull_plate(
    oci_ref_raw: &str,
    expected_hash: Option<&str>,
    out_dir: Option<&Path>,
    json: bool,
) -> Result<()> {
    let oci_ref = OciRef::parse(oci_ref_raw).map_err(anyhow::Error::msg)?;
    let res = pull_plate_oci(
        &oci_ref,
        expected_hash,
        out_dir,
        resolve_oci_token(None).as_deref(),
    )
    .map_err(anyhow::Error::msg)?;
    if json {
        return print_json(&res);
    }
    let comp = res
        .component_path
        .as_deref()
        .map_or_else(String::new, |p| format!(", component={p}"));
    println!(
        "plate pull ok: '{}' ({} file(s), blake3:{}) -> {}{comp}",
        res.plate,
        res.files_unpacked,
        &res.merkle_blake3[..16],
        res.installed_dir
    );
    Ok(())
}

pub(crate) fn cmd_push_plate(
    plate_target: &str,
    oci_ref_raw: &str,
    plates_dir: Option<&Path>,
    include_component: bool,
    json: bool,
) -> Result<()> {
    let oci_ref = OciRef::parse(oci_ref_raw).map_err(anyhow::Error::msg)?;
    let default_root = plates_dir.map_or_else(default_plates_root, Path::to_path_buf);
    let (plate_name, plates_root) =
        resolve_plate_target(Some(Path::new(plate_target)), &default_root)
            .map_err(anyhow::Error::msg)?;
    let res = push_plate_oci(
        &plate_name,
        &plates_root,
        &plate_search_roots(&plates_root),
        &oci_ref,
        include_component,
        resolve_oci_token(None).as_deref(),
    )
    .map_err(anyhow::Error::msg)?;
    if json {
        return print_json(&res);
    }
    let comp = res
        .component_bytes
        .map_or_else(String::new, |n| format!(", component={n}B"));
    println!(
        "plate push ok: '{}' -> {} (tar={}B{comp}, blake3:{}, {})",
        res.plate,
        res.reference,
        res.plate_tar_bytes,
        &res.merkle_blake3[..16],
        res.manifest_digest
    );
    Ok(())
}

fn format_permissions(effs: Option<&[String]>) -> String {
    match effs {
        None => "unconstrained".to_owned(),
        Some([]) => "none (pure)".to_owned(),
        Some(e) => e.join(", "),
    }
}

pub(crate) fn cmd_bootstrap(compiler_dir: &Path, out_dir: &Path, check_only: bool) -> Result<()> {
    if !check_only {
        fs::create_dir_all(out_dir)
            .with_context(|| format!("failed to create '{}'", out_dir.display()))?;
    }
    let plates_dir = Path::new("plates");
    let has_r0 = plates_dir.is_dir();
    let mut fs_host_mounts = BTreeMap::from([("compiler".to_owned(), compiler_dir.to_path_buf())]);
    for (k, d) in [("out", out_dir), ("r0", plates_dir)] {
        if d.exists() {
            fs_host_mounts.insert(k.to_owned(), d.to_path_buf());
        }
    }
    let bootstrap_cli = compiler_dir == Path::new("plates/compiler/.trn")
        && plates_dir.join("cli/_plate.trn.v.md").is_file();
    let fs_files: BTreeMap<String, Vec<u8>> = BOOTSTRAP_PASSES
        .iter()
        .copied()
        .chain([("cli", BOOTSTRAP_CLI_WASM)])
        .map(|(name, bytes)| (format!("seed/{name}.wasm"), bytes.to_vec()))
        .collect();
    let cfg = RunConfig {
        fuel_limit: 50_000_000_000,
        wasm_exec_max_fuel: 8_000_000_000,
        fs_files,
        fs_host_mounts,
        fs_read_only: check_only,
        fs_max_file_bytes: 16 * 1024 * 1024,
        allowed_effects_mask: Some(1 | 2 | 32 | 64 | 512 | 1024),
        smt_offline: true,
        ..RunConfig::default()
    };
    let out_label = out_dir.display().to_string();
    let msg_bytes = call_cli_framed(
        "run_bootstrap",
        &[
            WasmArg::Scalar(i64::from(check_only)),
            WasmArg::Scalar(i64::from(bootstrap_cli)),
            WasmArg::Scalar(i64::from(has_r0)),
            WasmArg::Bytes(out_label.as_bytes()),
        ],
        &cfg,
    )
    .map_err(anyhow::Error::msg)?;
    println!("{}", String::from_utf8_lossy(&msg_bytes));
    Ok(())
}

pub(crate) fn print_verify_dir_report(
    mode: u8,
    report: &terrane::spec::DirectoryVerifyReport,
    plate: &str,
    merkle16: &str,
) {
    let ok_cnt = report.results.iter().filter(|r| r.report.passed).count();
    for e in &report.results {
        let r = &e.report;
        println!(
            "  [{}] {} -> {} (proofs={}/{}, scenarios={}, wasm={}B, policies={})",
            if r.passed { "OK" } else { "FAILED" },
            r.spec,
            r.module,
            r.obligations_proved,
            r.obligations_total,
            r.scenarios_passed,
            r.wasm_bytes.unwrap_or(0),
            e.applied_policies.len()
        );
        for f in &r.failures {
            eprintln!("    [{}] {}", f.stage, f.message);
        }
    }
    let st = if report.passed { "ok" } else { "FAILED" };
    if mode == 1 {
        println!(
            "plate verify {st}: {plate} ({ok_cnt}/{} spec(s) passed, blake3:{merkle16})",
            report.specs_checked
        );
    } else {
        println!(
            "verify dir {st}: {ok_cnt}/{} spec(s) passed ({} policy file(s) applied)",
            report.specs_checked, report.policies_loaded
        );
    }
}
