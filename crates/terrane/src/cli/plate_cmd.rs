//! CLI subcommands for inspecting and verifying Terrane **Plates** (`_plate.trn.v.md`).

use crate::cli::cli_workspace::{format_plate_summary_wasm, format_verify_dir_report_wasm};
use crate::cli::self_host_cmd::{emit_native_binary, finalize_wasm_artifact, write_artifact_file};
use crate::cli::spec_cmd::default_plates_root;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use terrane::smt::Z3Config;
use terrane::spec::{
    HttpPlateServer, OciRef, ServePlateConfig, VerifyConfig, build_executable_plate,
    build_executable_plate_with_mode, default_build_output_path, inspect_plate, pull_plate_oci,
    push_plate_oci, resolve_oci_token, resolve_plate_target, run_executable_plate_with_config,
    verify_directory,
};
use terrane::wasm::{RunConfig, TypedVal};

pub(crate) fn cmd_plate_inspect(name: &str, plates_dir: &Path, json: bool) -> Result<()> {
    let plan = inspect_plate(name, plates_dir).map_err(anyhow::Error::msg)?;
    let summary = plan.summary();
    if json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        let effs = format_permissions(summary.allowed_effects.as_deref());
        let ep = summary.entrypoint.as_deref().unwrap_or("");
        let includes_csv = summary.includes.join(", ");
        let members_nul = plan
            .members
            .iter()
            .map(|m| {
                format!(
                    "{}  (fns={}, mod=blake3:{})",
                    m.namespace,
                    m.fn_count,
                    &m.module_hash[..12]
                )
            })
            .collect::<Vec<_>>()
            .join("\0");
        let text = format_plate_summary_wasm(
            &summary.name,
            &summary.merkle_hash,
            &effs,
            ep,
            &includes_csv,
            &members_nul,
            summary.members.len(),
        )?;
        print!("{text}");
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
    let target_dir = if plan.is_root {
        plates_dir.to_path_buf()
    } else {
        plates_dir.join(name)
    };
    let cfg = VerifyConfig {
        z3: Z3Config {
            binary: z3,
            ..Z3Config::default()
        },
        plate_search_roots: vec![plates_dir.to_path_buf()],
        ..VerifyConfig::default()
    };
    let report = verify_directory(&target_dir, &target_dir, &cfg).map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let (out, err) =
            format_verify_dir_report_wasm(1, &report, &plan.name, &plan.merkle_hash[..16])?;
        print!("{out}");
        eprint!("{err}");
    }
    if !report.passed {
        bail!("plate verification failed");
    }
    Ok(())
}

#[derive(Serialize)]
#[allow(clippy::struct_excessive_bools)]
struct PlateBuildSummary {
    plate: String,
    entrypoint: String,
    merkle_hash: String,
    allowed_effects: Option<Vec<String>>,
    out: String,
    bytes: usize,
    component: bool,
    aot: bool,
    native: bool,
    release: bool,
    verified: bool,
}

fn plate_search_roots(plates_root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![plates_root.to_path_buf()];
    let default_root = default_plates_root();
    if !roots.contains(&default_root) {
        roots.push(default_root);
    }
    for r in VerifyConfig::default().plate_search_roots {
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
    let default_root = default_plates_root();
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_root).map_err(anyhow::Error::msg)?;
    let search_roots = plate_search_roots(&plates_root);
    let built =
        build_executable_plate_with_mode(&plate_name, &plates_root, &search_roots, None, !native)
            .map_err(anyhow::Error::msg)?;

    if verify {
        let cfg = VerifyConfig {
            z3: Z3Config {
                binary: z3,
                ..Z3Config::default()
            },
            plate_search_roots: search_roots,
            ..VerifyConfig::default()
        };
        let report = verify_directory(&built.plate_dir, &built.plate_dir, &cfg)
            .map_err(anyhow::Error::msg)?;
        if !report.passed {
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
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create '{}'", parent.display()))?;
    }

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

    let summary = PlateBuildSummary {
        plate: built.plate.clone(),
        entrypoint: built.entrypoint.to_string(),
        merkle_hash: built.merkle_hash.clone(),
        allowed_effects: built.allowed_effects.clone(),
        out: out_path.display().to_string(),
        bytes: bytes.len(),
        component,
        aot,
        native,
        release,
        verified: verify,
    };
    if json {
        println!("{}", serde_json::to_string_pretty(&summary)?);
    } else {
        let perms = format_permissions(summary.allowed_effects.as_deref());
        println!(
            "build ok: {} ({}) -> {} ({} B {kind}, permissions={perms})",
            summary.plate, summary.entrypoint, summary.out, summary.bytes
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
    let default_root = default_plates_root();
    let (plate_name, plates_root) =
        resolve_plate_target(target, &default_root).map_err(anyhow::Error::msg)?;
    let search_roots = plate_search_roots(&plates_root);
    let built = build_executable_plate(&plate_name, &plates_root, &search_roots, fn_override)
        .map_err(anyhow::Error::msg)?;

    let raw_args: Vec<String> = if !trailing_args.is_empty() {
        trailing_args.to_vec()
    } else if !comma_args.trim().is_empty() {
        comma_args.split(',').map(|s| s.trim().to_owned()).collect()
    } else {
        Vec::new()
    };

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
        println!("{}", serde_json::to_string_pretty(&res)?);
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
    let mode = if release { "release" } else { "debug" };
    println!(
        "terrane serve: '{}' (mode={mode}, merkle=#{}) listening on http://{addr}",
        server.plate_name(),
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
    let token = resolve_oci_token(None);
    let res = pull_plate_oci(&oci_ref, expected_hash, out_dir, token.as_deref())
        .map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&res)?);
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
    let mut search_roots = vec![plates_root.clone()];
    for r in VerifyConfig::default().plate_search_roots {
        if !search_roots.contains(&r) {
            search_roots.push(r);
        }
    }
    let token = resolve_oci_token(None);
    let res = push_plate_oci(
        &plate_name,
        &plates_root,
        &search_roots,
        &oci_ref,
        include_component,
        token.as_deref(),
    )
    .map_err(anyhow::Error::msg)?;
    if json {
        println!("{}", serde_json::to_string_pretty(&res)?);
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
    effs.map_or_else(
        || "unconstrained".to_owned(),
        |e| {
            if e.is_empty() {
                "none (pure)".to_owned()
            } else {
                e.join(", ")
            }
        },
    )
}

pub(crate) fn cmd_bootstrap(compiler_dir: &Path, out_dir: &Path, check_only: bool) -> Result<()> {
    if !check_only {
        fs::create_dir_all(out_dir)
            .with_context(|| format!("failed to create '{}'", out_dir.display()))?;
    }
    let mut fs_host_mounts = std::collections::BTreeMap::new();
    fs_host_mounts.insert("compiler".to_owned(), compiler_dir.to_path_buf());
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
    let mut fs_files = std::collections::BTreeMap::new();
    for (name, bytes) in terrane::wasm::BOOTSTRAP_PASSES {
        fs_files.insert(format!("seed/{name}.wasm"), bytes.to_vec());
    }
    fs_files.insert(
        "seed/cli.wasm".to_owned(),
        terrane::wasm::BOOTSTRAP_CLI_WASM.to_vec(),
    );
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
    let raw = terrane::wasm::run_wasm_args(
        terrane::wasm::BOOTSTRAP_CLI_WASM,
        "run_bootstrap",
        &[
            terrane::wasm::WasmArg::Scalar(i64::from(check_only)),
            terrane::wasm::WasmArg::Scalar(i64::from(bootstrap_cli)),
            terrane::wasm::WasmArg::Scalar(i64::from(has_r0)),
            terrane::wasm::WasmArg::Bytes(out_label.as_bytes()),
        ],
        terrane::wasm::OutputKind::Bytes,
        &cfg,
    )
    .context("self-hosted cli.wasm::run_bootstrap failed")?
    .output_bytes
    .context("cli.wasm::run_bootstrap returned no bytes")?;
    let (&status, msg_bytes) = raw
        .split_first()
        .context("cli.wasm::run_bootstrap returned empty response")?;
    let msg = String::from_utf8_lossy(msg_bytes);
    if status != 0 {
        bail!("{msg}");
    }
    println!("{msg}");
    Ok(())
}
