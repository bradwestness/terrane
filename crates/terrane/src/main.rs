//! `terrane` CLI and JSON-RPC 2.0 stdio MCP compiler oracle server.

mod cli;

use anyhow::{Context, Result, bail};
use cli::{CliFields, mcp, plate_cmd, spec_cmd};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use terrane::wasm::tlv::{TlvReader, TlvWriter};
use terrane::wasm::{WasmArg, call_cli_bytes, call_cli_framed, is_wasm_component};

const CLI_BRIDGE_FUEL: u64 = 5_000_000;

type ParsedArgv = Result<(u8, Box<CliFields>), (bool, String)>;

fn parse_cli_argv(raw_args: &[String]) -> Result<ParsedArgv> {
    let argv_nul = raw_args.join("\0");
    let bytes = call_cli_bytes(
        "parse_argv",
        &[
            WasmArg::Bytes(argv_nul.as_bytes()),
            WasmArg::Bytes(env!("CARGO_PKG_VERSION").as_bytes()),
        ],
        CLI_BRIDGE_FUEL,
    )
    .context("self-hosted cli.wasm::parse_argv failed")?;
    let Some((&status, rest)) = bytes.split_first() else {
        bail!("cli.wasm::parse_argv returned empty output");
    };
    match status {
        1 | 2 => Ok(Err((
            status == 2,
            String::from_utf8_lossy(rest).into_owned(),
        ))),
        0 => {
            let (mut r, mut pos, mut f) = (
                TlvReader::new(rest, "parse_argv"),
                Vec::new(),
                CliFields::default(),
            );
            let cmd_id = r.read_u8()?;
            while r.remaining() > 0 {
                let (tag, val) = (r.read_u8()?, r.read_str()?);
                match tag {
                    1 => pos.push(val),
                    2..=9 | 22..=24 | 29 | 31 | 34 => f.flags |= 1u64 << u32::from(tag),
                    12 | 20 | 32 => f.lists.entry(tag).or_default().push(val),
                    10 | 11 | 13..=19 | 21 | 25..=28 | 30 | 33 | 35 => _ = f.vals.insert(tag, val),
                    other => bail!("unknown CLI TLV tag {other}"),
                }
            }
            f.pos = pos.into_iter();
            Ok(Ok((cmd_id, Box::new(f))))
        }
        other => bail!("cli.wasm::parse_argv returned unknown status {other}"),
    }
}

fn main() -> Result<()> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    match parse_cli_argv(&raw_args)? {
        Err((false, text)) => {
            print!("{text}");
            Ok(())
        }
        Err((true, msg)) => {
            eprint!("{msg}");
            std::process::exit(2);
        }
        Ok((cmd_id, mut f)) => dispatch_command(cmd_id, &mut f),
    }
}

fn dispatch_command(cmd_id: u8, f: &mut CliFields) -> Result<()> {
    let plates_arg = |f: &CliFields| f.path(19).unwrap_or_else(|| PathBuf::from("plates"));
    match cmd_id {
        1 => cli::cmd_check_self_hosted(&f.next_path("<file>")?, f.json()),
        2 => cli::cmd_prove_self_hosted(f),
        3 => cmd_graph(&f.next_path("<file>")?, f.json()),
        4 => cli::cmd_emit_self_hosted(f),
        5 => plate_cmd::cmd_build_plate(f),
        6 => dispatch_run(f),
        7 => spec_cmd::cmd_verify_dispatch(f),
        8 => plate_cmd::cmd_bootstrap(
            &f.path(18)
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn")),
            &f.path(14)
                .unwrap_or_else(|| PathBuf::from("plates/compiler/.trn/bootstrap")),
            f.has(8),
        ),
        9 => {
            let p = f.next_path("<spec>")?;
            let spec_md = cli::read_file(&p)?;
            let mp = terrane::spec::resolve_spec_module_path(&p);
            let mod_src = (mp.is_file() || mp.is_dir())
                .then(|| terrane::spec::read_module_source(&mp).ok())
                .flatten()
                .unwrap_or_default();
            let raw = terrane::wasm::call_cli_framed_default(
                "export_wit_with_module",
                &[
                    WasmArg::Bytes(spec_md.as_bytes()),
                    WasmArg::Bytes(mod_src.as_bytes()),
                ],
                500_000_000,
            )
            .map_err(anyhow::Error::msg)?;
            print!("{}", String::from_utf8_lossy(&raw));
            Ok(())
        }
        10 => {
            let dir = f.opt_path().unwrap_or_else(cli::default_plates_root);
            let out = f.path(14).context("missing --out")?;
            let r = terrane::spec::generate_api_docs_with_logo(&dir, &out, f.path(30).as_deref())
                .map_err(anyhow::Error::msg)?;
            if f.json() {
                return cli::print_json(&r);
            }
            println!(
                "doc ok: generated API docs for {} module(s), {} plate(s), {} function(s) -> {}",
                r.modules_documented, r.plates_indexed, r.functions_documented, r.out_dir
            );
            Ok(())
        }
        11 | 12 => cmd_lex_or_parse(cmd_id == 12, &f.next_path("<file>")?, f.json()),
        13 => plate_cmd::cmd_plate_inspect(&f.next_str("<name>")?, &plates_arg(f), f.json()),
        14 => plate_cmd::cmd_plate_verify(
            &f.next_str("<name>")?,
            &plates_arg(f),
            f.z3_bin(),
            f.json(),
        ),
        15 => mcp::serve_stdio(),
        16 => cmd_init(f),
        17 => {
            let out = query_std_catalog(
                f.pos.next().as_deref().unwrap_or(""),
                f.path(19).as_deref(),
                f.json(),
            )?;
            if f.json() {
                cli::print_json(&serde_json::from_str::<serde_json::Value>(&out)?)
            } else {
                print!("{out}");
                Ok(())
            }
        }
        18 => spec_cmd::cmd_test(f),
        19 => plate_cmd::cmd_serve(f),
        20 => spec_cmd::cmd_lint_dispatch(f),
        21 => cmd_openapi(f.opt_path().as_deref(), f.path(14).as_deref()),
        22 => plate_cmd::cmd_compose_plate(
            &f.next_path("<consumer.wasm>")?,
            f.list(32),
            &f.path(14).context("missing --out")?,
            f.json(),
        ),
        23 => plate_cmd::cmd_pull_plate(
            &f.next_str("<oci-ref>")?,
            f.str(33),
            f.path(14).as_deref(),
            f.json(),
        ),
        24 => plate_cmd::cmd_push_plate(
            &f.next_str("<plate>")?,
            &f.next_str("<oci-ref>")?,
            f.path(19).as_deref(),
            f.has(31),
            f.json(),
        ),
        other => bail!("unknown command id {other}"),
    }
}

fn cmd_graph(file: &Path, json_out: bool) -> Result<()> {
    let m = terrane::wasm::parse_module(
        &terrane::spec::read_module_source(file).map_err(anyhow::Error::msg)?,
    )?;
    let snap = terrane::ir::GraphStore::from_module(&m).snapshot();
    if json_out {
        return cli::print_json(&snap);
    }
    println!("module {}\nroot   blake3:{}", snap.module, snap.root_hash.0);
    for n in &snap.nodes {
        println!(
            "  {}  {}  eff=[{}]  contracts={}  callees={:?}",
            &n.hash.0[..n.hash.0.len().min(12)],
            n.name,
            n.effects.join(","),
            n.contract_count,
            n.callees
        );
    }
    Ok(())
}

fn cmd_openapi(target: Option<&Path>, out: Option<&Path>) -> Result<()> {
    let (mode, mount_root, vfs_target, label) = match target {
        Some(p) if p.is_file() => {
            let abs = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            let mount = abs
                .ancestors()
                .skip(1)
                .find(|a| {
                    matches!(
                        a.file_name().and_then(|n| n.to_str()),
                        Some("plates" | "specs")
                    )
                })
                .or_else(|| {
                    abs.ancestors()
                        .skip(1)
                        .filter(|a| a.join(terrane::spec::PLATE_FILENAME).is_file())
                        .last()
                })
                .unwrap_or_else(|| abs.parent().unwrap_or_else(|| Path::new(".")))
                .to_path_buf();
            let rel = abs
                .strip_prefix(&mount)
                .unwrap_or(&abs)
                .to_string_lossy()
                .replace('\\', "/");
            (0i64, mount, rel, p.display().to_string())
        }
        _ => {
            let (name, root) =
                terrane::spec::resolve_plate_target(target, &cli::default_plates_root())
                    .map_err(anyhow::Error::msg)?;
            (1i64, root, name.clone(), name)
        }
    };
    let rest = call_cli_framed(
        "export_openapi",
        &[
            WasmArg::Scalar(mode),
            WasmArg::Bytes(vfs_target.as_bytes()),
            WasmArg::Bytes(label.as_bytes()),
        ],
        &terrane::wasm::RunConfig::with_fs_root(mount_root.clone(), true, 500_000_000),
    )
    .map_err(anyhow::Error::msg)?;
    let mut r = TlvReader::new(&rest, "export_openapi");
    let spec_rel = r.read_str()?;
    let val: serde_json::Value = serde_json::from_slice(&rest[rest.len() - r.remaining()..])
        .context("doc_emit::emit_openapi_json produced bad JSON")?;
    let pretty = format!("{}\n", serde_json::to_string_pretty(&val)?);
    let Some(out_path) = out else {
        print!("{pretty}");
        return Ok(());
    };
    cli::ensure_parent_dir(out_path)?;
    std::fs::write(out_path, &pretty)
        .with_context(|| format!("failed to write '{}'", out_path.display()))?;
    let shown = if mode == 0 {
        label
    } else {
        mount_root.join(&spec_rel).display().to_string()
    };
    println!(
        "openapi ok: exported OpenAPI 3.1 from '{shown}' -> {} ({} bytes)",
        out_path.display(),
        pretty.len()
    );
    Ok(())
}

fn dispatch_run(f: &mut CliFields) -> Result<()> {
    let target = f.opt_path();
    if let Some(file) = target.as_deref().filter(|p| p.is_file()) {
        match file.extension().and_then(|e| e.to_str()) {
            Some("wasm") if std::fs::read(file).is_ok_and(|b| is_wasm_component(&b)) => {
                return plate_cmd::cmd_run_component_file(file, f);
            }
            Some("trn") => return cli::cmd_run_self_hosted(file, f),
            _ => {}
        }
    }
    plate_cmd::cmd_run_plate(target.as_deref(), f)
}

fn cmd_lex_or_parse(parse: bool, file: &Path, json: bool) -> Result<()> {
    let src = cli::read_file(file)?;
    if parse {
        let (s, _) = terrane::wasm::parse_sexpr_summary_with_wasm(
            terrane::wasm::BOOTSTRAP_LEXER_WASM,
            terrane::wasm::BOOTSTRAP_PARSER_WASM,
            &src,
        )??;
        if json {
            return cli::print_json(&s);
        }
        let (tf, nc, lb, lf, pb, pf, ar) = (
            s.top_level_forms,
            s.node_count,
            s.lexer_wasm_bytes,
            s.lex_fuel,
            s.parser_wasm_bytes,
            s.parse_fuel,
            s.total_arena_bytes,
        );
        println!(
            "self-hosted parse ok: {tf} form(s), {nc} AST nodes (lexer={lb}B/{lf} fuel, parser={pb}B/{pf} fuel, arena={ar}B)"
        );
    } else {
        let out = terrane::wasm::lex_with_wasm(terrane::wasm::BOOTSTRAP_LEXER_WASM, &src)?;
        if json {
            return cli::print_json(&out);
        }
        let (nt, wb, fu, ar) = (
            out.tokens.len(),
            out.wasm_bytes,
            out.fuel_consumed,
            out.arena_bytes_used,
        );
        println!("self-hosted lex ok: {nt} tokens (lexer_wasm={wb}B, fuel={fu}, arena={ar}B)");
    }
    Ok(())
}

fn cmd_init(f: &mut CliFields) -> Result<()> {
    let mode = if f.has(22) {
        1u8
    } else {
        u8::from(f.has(23)) * 2
    };
    let mode_name = ["app", "lib", "workspace"][usize::from(mode)];
    let (target_dir, slug) = if let Some(raw) = f.pos.next() {
        let dir = PathBuf::from(&raw);
        let slug = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&raw)
            .to_owned();
        (dir, slug)
    } else {
        let cwd = std::env::current_dir().context("failed to read current working directory")?;
        let leaf = cwd.file_name().and_then(|s| s.to_str()).unwrap_or("app");
        let bytes = call_cli_bytes(
            "derive_project_slug",
            &[WasmArg::Bytes(leaf.as_bytes())],
            CLI_BRIDGE_FUEL,
        )
        .context("cli.wasm::derive_project_slug failed")?;
        (
            PathBuf::from("."),
            String::from_utf8(bytes).unwrap_or_else(|_| "app".to_owned()),
        )
    };
    std::fs::create_dir_all(&target_dir)
        .with_context(|| format!("failed to create '{}'", target_dir.display()))?;
    let cfg = cli::cli_fs_cfg(Some(target_dir.clone()), BTreeMap::new(), false, 50_000_000);
    let args = [
        WasmArg::Bytes(slug.as_bytes()),
        WasmArg::Scalar(i64::from(mode)),
        WasmArg::Scalar(i64::from(f.has(24))),
    ];
    let rest = call_cli_framed("init_project", &args, &cfg).map_err(anyhow::Error::msg)?;
    let files = TlvReader::new(&rest, "init_project").read_str_list()?;
    if f.json() {
        return cli::print_json(&serde_json::json!({
            "project": slug, "mode": mode_name, "dir": target_dir.display().to_string(), "files": files,
        }));
    }
    println!(
        "Initialized Terrane {mode_name} '{slug}' in {} ({} files):",
        target_dir.display(),
        files.len()
    );
    for file in &files {
        println!("  {file}");
    }
    let next = if target_dir == Path::new(".") {
        "terrane verify".into()
    } else {
        format!("cd {} && terrane verify", target_dir.display())
    };
    println!("Next: {next}");
    Ok(())
}

pub(crate) fn query_std_catalog(
    filter: &str,
    plates_dir: Option<&Path>,
    json: bool,
) -> Result<String> {
    let candidate = match plates_dir {
        Some(d) if d.join("std").is_dir() => Some(d.join("std")),
        Some(d) if d.is_dir() => Some(d.to_path_buf()),
        Some(_) => None,
        None => Some(PathBuf::from("plates/std")).filter(|p| p.is_dir()),
    };
    let (fs_host_root, fs_files) = candidate.map_or_else(
        || {
            (
                None,
                terrane::spec::EMBEDDED_STD_SPECS
                    .iter()
                    .map(|&(k, v)| (k.to_owned(), v.as_bytes().to_vec()))
                    .collect(),
            )
        },
        |r| (Some(r), BTreeMap::new()),
    );
    let cfg = cli::cli_fs_cfg(fs_host_root, fs_files, true, 500_000_000);
    let rest = call_cli_framed(
        "list_std_catalog",
        &[
            WasmArg::Bytes(filter.as_bytes()),
            WasmArg::Scalar(i64::from(json)),
        ],
        &cfg,
    )
    .map_err(anyhow::Error::msg)?;
    String::from_utf8(rest).context("non-UTF-8 std catalog output")
}

pub(crate) fn format_prove_report(
    r: &terrane::smt::ProofReport,
    vcgen_bytes: usize,
    fuel: u64,
    arena: u32,
) -> String {
    use terrane::smt::ObligationStatus::{Counterexample, Proved, Unknown};
    let mut w = TlvWriter::with_capacity(256);
    w.push_u32_str(&r.module);
    for n in [r.proved, r.total, vcgen_bytes] {
        w.push_u32(n);
    }
    w.push_u64(fuel);
    w.push_u32(arena as usize);
    w.push_u8(u8::from(r.telemetry.is_some()));
    if let Some(t) = &r.telemetry {
        for n in [t.pool_used, t.pool_cap, u64::from(t.pool_pct)] {
            w.push_u32(usize::try_from(n).unwrap_or(usize::MAX));
        }
        w.push_u64(t.total_ms);
        w.push_u32(t.per_fn.len());
        for f in &t.per_fn {
            w.push_u32_str(&f.function);
            w.push_u32(f.proved);
            w.push_u32(f.obligations);
            w.push_u64(f.elapsed_ms);
            w.push_u64(f.max_obligation_ms);
        }
    }
    w.push_u32(r.obligations.len());
    for ob in &r.obligations {
        w.push_u8(match ob.status {
            Proved => 0,
            Counterexample => 1,
            Unknown => 2,
        });
        for s in [&ob.function, &ob.kind, &ob.description] {
            w.push_u32_str(s);
        }
        w.push_u32_str(
            &ob.counterexample
                .as_ref()
                .map_or_else(String::new, |c| format!("{c:?}")),
        );
    }
    call_cli_bytes(
        "format_prove_report",
        &[WasmArg::Bytes(&w.into_vec())],
        50_000_000,
    )
    .ok()
    .and_then(|b| String::from_utf8(b).ok())
    .unwrap_or_default()
}
