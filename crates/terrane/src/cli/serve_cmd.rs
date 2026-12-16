//! CLI handler for `terrane serve [target] [--host <ip>] [--port <u16>] [--verify] [--fs-root <dir>] [--fs-read-only] [--z3 <path>]`.

use crate::cli::spec_cmd::default_plates_root;
use anyhow::Result;
use std::path::Path;
use terrane::spec::{HttpPlateServer, ServePlateConfig};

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
