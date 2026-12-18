//! CLI subcommands for inspecting, verifying, building, serving, pulling, pushing, and bootstrapping Terrane Plates.

use crate::cli::init_cmd::{collect_cli_args, ensure_parent_dir, print_json};
use crate::cli::self_host_cmd::{emit_native_binary, finalize_wasm_artifact, write_artifact_file};
use crate::cli::spec_cmd::default_plates_root;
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
use terrane::wasm::{BOOTSTRAP_CLI_WASM, BOOTSTRAP_PASSES, RunConfig, TypedVal, WasmArg};

pub(crate) fn cmd_plate_inspect(name: &str, plates_dir: &Path, json: bool) -> Result<()> {
    let plan = inspect_plate(name, plates_dir).map_err(anyhow::Error::msg)?;
    let summary = plan.summary();
    if json {
        print_json(&summary)?;
    } else {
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
    for r in
        std::iter::once(default_plates_root()).chain(VerifyConfig::default().plate_search_roots)
    {
        if !roots.contains(&r) {
            roots.push(r);
        }
    }
    roots
}

#[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
pub(crate) fn cmd_build_plate(
    target: Option<&Path>,
    out: Option<&Path>,
    component: bool,
    aot: bool,
    release: bool,
    native: bool,
    verify: bool,
    z3: String,
    json: bool,
) -> Result<()> {
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_plates_root()).map_err(anyhow::Error::msg)?;
    let search_roots = plate_search_roots(&plates_root);
    let built =
        build_executable_plate_with_mode(&plate_name, &plates_root, &search_roots, None, !native)
            .map_err(anyhow::Error::msg)?;
    if verify {
        let mut cfg = VerifyConfig::with_z3(z3);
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
    let out_path = out.map_or_else(
        || {
            let p = default_build_output_path(&built, aot);
            if native { p.with_extension("") } else { p }
        },
        Path::to_path_buf,
    );
    ensure_parent_dir(&out_path)?;
    let (bytes, kind) = if native {
        emit_native_binary(&terrane::ir::format_module(&built.module))?
    } else {
        finalize_wasm_artifact(
            built.wasm_bytes.clone(),
            Some(&built.module),
            None,
            component,
            aot,
            release,
        )?
    };
    write_artifact_file(&out_path, &bytes, native)?;
    if json {
        print_json(&json!({
            "plate": built.plate, "entrypoint": built.entrypoint.to_string(),
            "merkle_hash": built.merkle_hash, "allowed_effects": built.allowed_effects,
            "out": out_path.display().to_string(), "bytes": bytes.len(),
            "component": component, "aot": aot, "native": native, "release": release, "verified": verify,
        }))?;
    } else {
        let perms = format_permissions(built.allowed_effects.as_deref());
        println!(
            "build ok: {} ({}) -> {} ({} B {kind}, permissions={perms})",
            built.plate,
            built.entrypoint,
            out_path.display(),
            bytes.len()
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_run_plate(
    target: Option<&Path>,
    fn_override: Option<&str>,
    comma_args: &str,
    trailing_args: &[String],
    seed: u64,
    fuel: Option<u64>,
    json: bool,
    fs_root: Option<&Path>,
    fs_read_only: bool,
    release: bool,
) -> Result<()> {
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_plates_root()).map_err(anyhow::Error::msg)?;
    let built = build_executable_plate(
        &plate_name,
        &plates_root,
        &plate_search_roots(&plates_root),
        fn_override,
    )
    .map_err(anyhow::Error::msg)?;
    let raw_args = collect_cli_args(comma_args, trailing_args);
    let base_cfg = RunConfig {
        seed,
        fuel_limit: fuel.unwrap_or(1_000_000),
        release,
        fs_host_root: fs_root.map(Path::to_path_buf),
        fs_read_only,
        ..RunConfig::default()
    };
    let res = run_executable_plate_with_config(&built, &raw_args, &base_cfg)
        .map_err(anyhow::Error::msg)?;
    if json {
        print_json(&res)?;
    } else {
        if !res.stdout.is_empty() {
            print!("{}", res.stdout);
        }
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

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_serve(
    target: Option<&Path>,
    host: Option<String>,
    port: Option<u16>,
    verify: bool,
    z3: String,
    fs_root: Option<&Path>,
    fs_read_only: bool,
    release: bool,
) -> Result<()> {
    let cfg = ServePlateConfig {
        host: host.unwrap_or_else(|| "127.0.0.1".to_owned()),
        port: port.unwrap_or(8080),
        plates_root: default_plates_root(),
        fs_root: fs_root.map(Path::to_path_buf),
        fs_read_only,
        verify_before_serve: verify,
        z3_binary: z3,
        release,
    };
    let server = HttpPlateServer::bind(target, &cfg)?;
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
        print_json(&res)?;
    } else {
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
    }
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
        print_json(&res)?;
    } else {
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
    }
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
    let mut fs_host_mounts = BTreeMap::from([("compiler".to_owned(), compiler_dir.to_path_buf())]);
    if out_dir.exists() {
        fs_host_mounts.insert("out".to_owned(), out_dir.to_path_buf());
    }
    let plates_dir = Path::new("plates");
    let has_r0 = plates_dir.is_dir();
    if has_r0 {
        fs_host_mounts.insert("r0".to_owned(), plates_dir.to_path_buf());
    }
    let bootstrap_cli = compiler_dir == Path::new("plates/compiler/.trn")
        && plates_dir.join("cli/_plate.trn.v.md").is_file();
    let mut fs_files: BTreeMap<String, Vec<u8>> = BOOTSTRAP_PASSES
        .iter()
        .map(|&(name, bytes)| (format!("seed/{name}.wasm"), bytes.to_vec()))
        .collect();
    fs_files.insert("seed/cli.wasm".to_owned(), BOOTSTRAP_CLI_WASM.to_vec());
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
    let msg_bytes = terrane::wasm::call_cli_framed(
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
    for entry in &report.results {
        let r = &entry.report;
        let tag = if r.passed { "OK" } else { "FAILED" };
        println!(
            "  [{tag}] {} -> {} (proofs={}/{}, scenarios={}, wasm={}B, policies={})",
            r.spec,
            r.module,
            r.obligations_proved,
            r.obligations_total,
            r.scenarios_passed,
            r.wasm_bytes.unwrap_or(0),
            entry.applied_policies.len()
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
