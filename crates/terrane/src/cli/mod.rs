//! Shared CLI field helpers, artifact emitters, and self-hosted compiler CLI subcommands
//! (`lex`, `parse`, `check`, `prove`, `emit`, `run`, and `verify --self-hosted`).

pub(crate) mod mcp;
pub(crate) mod plate_cmd;
pub(crate) mod spec_cmd;

use anyhow::{Context, Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use terrane::smt::Z3Config;
use terrane::wasm::{
    BOOTSTRAP_EMITTER_WASM, BOOTSTRAP_VCGEN_WASM, CompileVerifyOutcome, CompileVerifyOutput,
    CompileVerifyRequest, RunConfig, SelfHostCheckOutput, SmtMode, WasmArg, bootstrap_pipeline,
    call_cli_framed_default, emit_component, parse_module, precompile_aot, precompile_aot_release,
    precompile_component_aot, run_compile_verify_self_hosted, run_wasm,
    verify_with_self_hosted_pipeline_mode,
};

pub(crate) const DEFAULT_RUN_SEED: u64 = 0x5EED_CAFE_1234_5678;
pub(crate) const DEFAULT_VERIFY_SEED: u64 = 0x7E44_A4E0_0000_0001;
const CLI_FS_CAP_MASK: u16 = 1 | 2 | 32 | 64 | 512 | 1024;

#[derive(Default)]
pub(crate) struct CliFields {
    pub(crate) pos: std::vec::IntoIter<String>,
    pub(crate) flags: u64,
    pub(crate) vals: BTreeMap<u8, String>,
    pub(crate) lists: BTreeMap<u8, Vec<String>>,
}

impl CliFields {
    pub(crate) fn has(&self, tag: u8) -> bool {
        (self.flags & (1u64 << u32::from(tag))) != 0
    }
    pub(crate) fn json(&self) -> bool {
        self.has(2)
    }
    pub(crate) fn next_str(&mut self, lbl: &str) -> Result<String> {
        self.pos.next().with_context(|| format!("missing {lbl}"))
    }
    pub(crate) fn opt_path(&mut self) -> Option<PathBuf> {
        self.pos.next().map(PathBuf::from)
    }
    pub(crate) fn next_path(&mut self, lbl: &str) -> Result<PathBuf> {
        self.opt_path().with_context(|| format!("missing {lbl}"))
    }
    pub(crate) fn str(&self, tag: u8) -> Option<&str> {
        self.vals.get(&tag).map(String::as_str)
    }
    pub(crate) fn path(&self, tag: u8) -> Option<PathBuf> {
        self.vals.get(&tag).map(PathBuf::from)
    }
    pub(crate) fn list(&self, tag: u8) -> &[String] {
        self.lists.get(&tag).map_or(&[], Vec::as_slice)
    }
    pub(crate) fn z3_bin(&self) -> String {
        self.str(10).unwrap_or("z3").to_owned()
    }
    pub(crate) fn plates_or_default(&self) -> PathBuf {
        self.path(19).unwrap_or_else(|| PathBuf::from("plates"))
    }
    pub(crate) fn seed(&self, default: u64) -> Result<u64> {
        Ok(self.parse(16, "--seed")?.unwrap_or(default))
    }
    pub(crate) fn smt_mode_opt(&self) -> Result<Option<SmtMode>> {
        Ok(self
            .has(4)
            .then_some(SmtMode::Checked)
            .or(self.parse(11, "--smt-mode")?))
    }
    pub(crate) fn parse<T: std::str::FromStr>(&self, tag: u8, flag: &str) -> Result<Option<T>>
    where
        T::Err: std::fmt::Display,
    {
        self.str(tag)
            .map(|v| {
                v.parse()
                    .map_err(|e| anyhow::anyhow!("invalid {flag} '{v}': {e}"))
            })
            .transpose()
    }
    pub(crate) fn run_cfg(&self, default_seed: u64) -> Result<RunConfig> {
        Ok(RunConfig {
            seed: self.seed(default_seed)?,
            fuel_limit: self.parse(17, "--fuel")?.unwrap_or(1_000_000),
            release: self.has(29),
            fs_host_root: self.path(21),
            fs_read_only: self.has(9),
            ..RunConfig::default()
        })
    }
    pub(crate) fn collect_args(&self) -> Vec<String> {
        let trailing = self.list(20);
        if !trailing.is_empty() {
            trailing.to_vec()
        } else if let Some(raw) = self.str(15).filter(|s| !s.trim().is_empty()) {
            raw.split(',').map(|s| s.trim().to_owned()).collect()
        } else {
            Vec::new()
        }
    }
}

pub(crate) fn read_file(p: &Path) -> Result<String> {
    fs::read_to_string(p).with_context(|| format!("failed to read '{}'", p.display()))
}

pub(crate) fn print_json(val: &impl serde::Serialize) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(val)?);
    Ok(())
}

pub(crate) fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create '{}'", parent.display()))?;
    }
    Ok(())
}

pub(crate) fn cli_fs_cfg(
    fs_host_root: Option<PathBuf>,
    fs_files: BTreeMap<String, Vec<u8>>,
    fs_read_only: bool,
    fuel_limit: u64,
) -> RunConfig {
    RunConfig {
        fuel_limit,
        fs_host_root,
        fs_files,
        fs_read_only,
        allowed_effects_mask: Some(CLI_FS_CAP_MASK),
        smt_offline: true,
        wasm_exec_offline: true,
        ..RunConfig::default()
    }
}

pub(crate) fn module_stem(file: &Path) -> &str {
    file.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("module")
}

pub(crate) fn print_check_diagnostics(file: &Path, report: &SelfHostCheckOutput) {
    let label = file.display().to_string();
    for d in &report.diagnostics {
        eprintln!("{}", d.format_with_prefix(Some(&label), true));
    }
}

pub(crate) fn emit_and_write_artifact(
    out: &Path,
    wasm: Vec<u8>,
    module: Option<&terrane::ir::Module>,
    source: &str,
    f: &CliFields,
) -> Result<(usize, &'static str)> {
    let (component, aot, release, native) = (f.has(31), f.has(6), f.has(29), f.has(34));
    let (bytes, kind) = if native {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        let (export, kind) = ("emit_native_macho_arm64", "native ARM64 Mach-O");
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        let (export, kind) = ("emit_native_elf64_x86_64", "native Linux x86-64 ELF64");
        (
            call_cli_framed_default(export, &[WasmArg::Bytes(source.as_bytes())], 4_000_000_000)
                .map_err(anyhow::Error::msg)?,
            kind,
        )
    } else {
        let payload = if component {
            let owned;
            let m = if let Some(m) = module {
                m
            } else {
                owned = parse_module(source)?;
                &owned
            };
            emit_component(&wasm, m)?
        } else {
            wasm
        };
        match (component, aot, release) {
            (true, true, r) => (
                precompile_component_aot(&payload, r)?,
                if r {
                    "WebAssembly Component AOT release (.cwasm)"
                } else {
                    "WebAssembly Component AOT (.cwasm)"
                },
            ),
            (true, false, _) => (payload, "WebAssembly Component (.wasm)"),
            (false, true, true) => (
                precompile_aot_release(&payload)?,
                "Cranelift AOT release (.cwasm)",
            ),
            (false, true, false) => (precompile_aot(&payload)?, "Cranelift AOT (.cwasm)"),
            (false, false, _) => (payload, "WebAssembly (.wasm)"),
        }
    };
    ensure_parent_dir(out)?;
    fs::write(out, &bytes).with_context(|| format!("failed to write '{}'", out.display()))?;
    #[cfg(unix)]
    if native {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(out, fs::Permissions::from_mode(0o755))
            .with_context(|| format!("failed to chmod '{}'", out.display()))?;
    }
    Ok((bytes.len(), kind))
}

pub(crate) fn run_prove_source(
    mod_name: &str,
    source: &str,
    z3_bin: &str,
    smt_mode: SmtMode,
    use_cache: bool,
    targets: Option<&BTreeSet<String>>,
) -> Result<CompileVerifyOutput, String> {
    let cfg = Z3Config {
        binary: z3_bin.to_owned(),
        use_cache,
        ..Z3Config::default()
    };
    let req = CompileVerifyRequest {
        do_prove: true,
        smt_mode,
        proof_targets: targets,
        z3: Some(&cfg),
        ..CompileVerifyRequest::new(mod_name, source)
    };
    run_compile_verify_self_hosted(&req).map_err(|e| e.to_string())
}

fn load_linked_src(file: &Path) -> Result<String> {
    terrane::spec::resolve_linked_trn_source(file)
        .map_err(anyhow::Error::msg)
        .with_context(|| format!("failed to load '{}'", file.display()))
}

fn bail_if_check_failed(file: &Path, out: &CompileVerifyOutput, action: &str) -> Result<()> {
    if out.outcome == CompileVerifyOutcome::CheckFailed {
        print_check_diagnostics(file, &out.check);
        bail!(
            "self-hosted check failed ({} diagnostic(s)); cannot {action}",
            out.check.diag_count
        );
    }
    Ok(())
}

fn compile_checked_wasm(
    file: &Path,
    spec_path: Option<&Path>,
    action: &str,
    do_emit: bool,
) -> Result<(String, Option<terrane::ir::Module>, CompileVerifyOutput)> {
    let (source, module, filter_exports) = if let Some(sp) = spec_path {
        let module =
            parse_module(&terrane::spec::read_module_source(file).map_err(anyhow::Error::msg)?)?;
        let spec = terrane::spec::parse_spec(&read_file(sp)?)?;
        let exports: BTreeSet<String> = spec.exports.iter().map(|e| e.name.clone()).collect();
        let eff = if spec.deps.is_empty() {
            module
        } else {
            let roots = terrane::spec::VerifyConfig::default().plate_search_roots;
            terrane::spec::resolve_and_link(&spec, &module, &roots)
                .map_err(|e| {
                    anyhow::anyhow!(
                        "dependency linking failed:\n  {}",
                        e.into_iter()
                            .map(|f| f.message)
                            .collect::<Vec<_>>()
                            .join("\n  ")
                    )
                })?
                .module
        };
        (terrane::ir::format_module(&eff), Some(eff), Some(exports))
    } else {
        (load_linked_src(file)?, None, None)
    };
    let req = CompileVerifyRequest {
        do_emit,
        filter_exports: filter_exports.as_ref(),
        ..CompileVerifyRequest::new(module_stem(file), &source)
    };
    let compiled = run_compile_verify_self_hosted(&req)?;
    bail_if_check_failed(file, &compiled, action)?;
    Ok((source, module, compiled))
}

pub(crate) fn cmd_check_self_hosted(file: &Path, json: bool) -> Result<()> {
    let source = load_linked_src(file)?;
    let mut out =
        run_compile_verify_self_hosted(&CompileVerifyRequest::new(module_stem(file), &source))?;
    let limits = terrane::spec::resolve_ancestor_complexity_limits(file);
    for (_, diag) in terrane::spec::check_path_complexity_diagnostics(file, limits) {
        out.check.ok = false;
        out.check.diag_count += 1;
        out.check.diagnostics.push(diag);
    }
    let r = &out.check;
    if json {
        print_json(r)?;
    } else if r.ok {
        let eff = if r.effects.is_empty() {
            "pure".to_owned()
        } else {
            r.effects.join(",")
        };
        println!(
            "self-hosted check ok: {} function(s), effects=[{eff}], contracts={} (checker={}B, fuel={}, arena={}B)",
            r.fn_count, r.contract_count, r.checker_wasm_bytes, r.check_fuel, r.total_arena_bytes
        );
    } else {
        print_check_diagnostics(file, r);
    }
    if !r.ok {
        bail!("self-hosted check failed ({} diagnostic(s))", r.diag_count);
    }
    Ok(())
}

pub(crate) fn cmd_emit_self_hosted(f: &mut CliFields) -> Result<()> {
    let (file, out) = (f.next_path("<file>")?, f.path(14).context("missing --out")?);
    let (source, module, compiled) =
        compile_checked_wasm(&file, f.path(13).as_deref(), "emit Wasm", !f.has(34))?;
    let (nbytes, kind) =
        emit_and_write_artifact(&out, compiled.wasm_bytes, module.as_ref(), &source, f)?;
    println!(
        "self-hosted emit ok ({kind}): {} ({nbytes} bytes; emitter={}B, fuel={}, arena={}B)",
        out.display(),
        BOOTSTRAP_EMITTER_WASM.len(),
        compiled.emit_fuel,
        compiled.total_child_arena
    );
    Ok(())
}

pub(crate) fn cmd_run_self_hosted(file: &Path, f: &CliFields) -> Result<()> {
    let fn_name = f
        .list(12)
        .last()
        .map(String::as_str)
        .context("--fn <FUNCTION> is required when running a raw '.trn' file")?;
    let args: Vec<i64> = f
        .str(15)
        .unwrap_or("")
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse()
                .map_err(|_| anyhow::anyhow!("invalid integer argument '{s}'"))
        })
        .collect::<Result<_>>()?;
    let (_, _, compiled) = compile_checked_wasm(file, f.path(13).as_deref(), "run", true)?;
    let res = run_wasm(
        &compiled.wasm_bytes,
        fn_name,
        &args,
        &f.run_cfg(DEFAULT_RUN_SEED)?,
    )?;
    if f.json() {
        return print_json(&res);
    }
    print!("{}", res.stdout);
    println!(
        "result={}  fuel={}  arena_bytes={}  io_log={:?}",
        res.return_value.as_deref().unwrap_or("unit"),
        res.fuel_consumed,
        res.arena_bytes_used,
        res.io_log
    );
    Ok(())
}

pub(crate) fn cmd_prove_self_hosted(f: &mut CliFields) -> Result<()> {
    let file = f.next_path("<file>")?;
    let source = load_linked_src(&file)?;
    let targets: BTreeSet<String> = f.list(12).iter().cloned().collect();
    let compiled = run_prove_source(
        module_stem(&file),
        &source,
        &f.z3_bin(),
        f.smt_mode_opt()?.unwrap_or(SmtMode::Int),
        !f.has(5),
        (!targets.is_empty()).then_some(&targets),
    )
    .map_err(anyhow::Error::msg)?;
    bail_if_check_failed(&file, &compiled, "prove")?;
    let report = compiled
        .smt_report
        .context("self-hosted proof driver returned no SMT report")?
        .map_err(anyhow::Error::msg)?;
    if f.json() {
        print_json(&report)?;
    } else {
        print!(
            "{}",
            crate::format_prove_report(
                &report,
                BOOTSTRAP_VCGEN_WASM.len(),
                compiled.vcgen_fuel,
                compiled.total_child_arena
            )
        );
    }
    if !report.all_proved {
        bail!("self-hosted proof failed ({} unproved)", report.failed);
    }
    Ok(())
}

pub(crate) fn cmd_verify_self_hosted(
    spec_path: &Path,
    mod_path: &Path,
    f: &CliFields,
    smt_mode: Option<SmtMode>,
) -> Result<()> {
    let spec_src = read_file(spec_path)?;
    let mod_src = load_linked_src(mod_path)?;
    let policy_srcs: Vec<String> = spec_path
        .parent()
        .map_or_else(Vec::new, terrane::spec::policy::ancestor_plate_files)
        .iter()
        .map(|p| read_file(p))
        .collect::<Result<_>>()?;
    let policy_refs: Vec<&str> = policy_srcs.iter().map(String::as_str).collect();
    let cfg = Z3Config {
        binary: f.z3_bin(),
        ..Z3Config::default()
    };
    let out = verify_with_self_hosted_pipeline_mode(
        &bootstrap_pipeline(),
        &policy_refs,
        &spec_src,
        &mod_src,
        smt_mode,
        &cfg,
    )?;
    if f.json() {
        println!("{}", out.verdict_json);
    } else if out.passed {
        println!(
            "self-hosted verify ok (8-pass Wasm): proofs={}/{}, exports={}, wasm={}B, compiler_fuel={}",
            out.obligations_proved,
            out.obligations_total,
            out.matched_exports,
            out.wasm_bytes.len(),
            out.total_compiler_fuel
        );
    } else {
        eprintln!("self-hosted verify FAILED: {}", out.verdict_json);
    }
    if !out.passed {
        bail!("self-hosted verify failed (fail_mask={:#x})", out.fail_mask);
    }
    Ok(())
}
