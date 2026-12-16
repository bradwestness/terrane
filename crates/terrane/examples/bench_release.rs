//! Reproducible benchmark comparing Terrane Debug (fuel ON), Terrane Release (`--release`,
//! fuel OFF + Cranelift `OptLevel::Speed`), and Native `rustc -O` Rust across real workloads:
//!
//! 1. Tight non-closed-form PRNG mixing loop (`lcg_mix(1_000_000)`)
//! 2. Cryptographic BLAKE3-256 (`std/alloc/blake3::blake3_digest` on 64 KB vs Rust SIMD crate)
//! 3. RFC 8259 JSON validation (`std/json/parser::validate` on ~20 KB payload vs `serde_json`)
//! 4. HTTP API Plate dispatch (`plates/orders_api` `GET /health` via `HttpPlateServer`)
//!
//! Run with:
//!   `cargo run --release --example bench_release`

use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use terrane::spec::{HttpPlateServer, ServePlateConfig, resolve_linked_trn_source};
use terrane::wasm::{
    OutputKind, RunConfig, emit_wasm, parse_module, run_wasm, run_wasm_with_bytes,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn measure_us(iters: u32, mut f: impl FnMut()) -> f64 {
    for _ in 0..3 {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed: Duration = start.elapsed();
    elapsed.as_secs_f64() * 1_000_000.0 / f64::from(iters)
}

fn native_lcg_mix(n: i64) -> i64 {
    let mut x: i64 = 1;
    let mut i: i64 = 0;
    while i < n {
        x = x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        x ^= (x.cast_unsigned() >> 17).cast_signed();
        i = i.wrapping_add(1);
    }
    x
}

fn print_row(name: &str, dbg_us: f64, rel_us: f64, native_us: Option<f64>) {
    let speedup = dbg_us / rel_us;
    match native_us {
        Some(nat) => {
            let ratio = rel_us / nat;
            println!(
                "| {name:<32} | {dbg_us:>10.1} us | {rel_us:>10.1} us | {speedup:>6.2}x | {nat:>10.1} us | {ratio:>6.2}x |"
            );
        }
        None => {
            println!(
                "| {name:<32} | {dbg_us:>10.1} us | {rel_us:>10.1} us | {speedup:>6.2}x | {:>13} | {:>7} |",
                "n/a", "n/a"
            );
        }
    }
}

fn bench_lcg_mix(dbg_cfg: &RunConfig, rel_cfg: &RunConfig) {
    let mix_mod = parse_module(
        "(module bench_mix
           (fn lcg_mix
             (params (val n i64))
             (eff)
             (ret i64)
             (body
               (let_mut x 1)
               (let_mut i 0)
               (while (lt i n)
                 (set x (add (mul x 6364136223846793005) 1))
                 (set x (bxor x (shr_u x 17)))
                 (set i (add i 1)))
               (ret x))))",
    )
    .expect("parse bench_mix");
    let mix_wasm = emit_wasm(&mix_mod).expect("emit bench_mix");
    let mix_dbg = measure_us(40, || {
        let r = run_wasm(&mix_wasm, "lcg_mix", &[black_box(1_000_000)], dbg_cfg).expect("dbg");
        black_box(r.return_value);
    });
    let mix_rel = measure_us(100, || {
        let r = run_wasm(&mix_wasm, "lcg_mix", &[black_box(1_000_000)], rel_cfg).expect("rel");
        black_box(r.return_value);
    });
    let mix_nat = measure_us(100, || {
        black_box(native_lcg_mix(black_box(1_000_000)));
    });
    print_row("lcg_mix(1_000_000)", mix_dbg, mix_rel, Some(mix_nat));
}

fn bench_blake3(root: &Path, dbg_cfg: &RunConfig, rel_cfg: &RunConfig) {
    let blake_src =
        resolve_linked_trn_source(&root.join("plates/std/alloc/.trn/blake3.trn")).expect("blake3");
    let blake_wasm = emit_wasm(&parse_module(&blake_src).expect("parse")).expect("emit");
    let payload_64k: Vec<u8> = (0..65_536usize)
        .map(|i| u8::try_from(i & 0xFF).unwrap())
        .collect();
    let b3_dbg = measure_us(20, || {
        let r = run_wasm_with_bytes(
            &blake_wasm,
            "blake3_digest",
            black_box(&payload_64k),
            &[],
            OutputKind::Bytes,
            dbg_cfg,
        )
        .expect("b3 dbg");
        black_box(r.output_bytes);
    });
    let b3_rel = measure_us(50, || {
        let r = run_wasm_with_bytes(
            &blake_wasm,
            "blake3_digest",
            black_box(&payload_64k),
            &[],
            OutputKind::Bytes,
            rel_cfg,
        )
        .expect("b3 rel");
        black_box(r.output_bytes);
    });
    let b3_nat = measure_us(200, || {
        black_box(blake3::hash(black_box(&payload_64k)));
    });
    print_row(
        "blake3_digest (64 KB, vs SIMD)",
        b3_dbg,
        b3_rel,
        Some(b3_nat),
    );
}

fn bench_json_validate(root: &Path, dbg_cfg: &RunConfig, rel_cfg: &RunConfig) {
    let json_src =
        resolve_linked_trn_source(&root.join("plates/std/json/.trn/parser.trn")).expect("json");
    let json_wasm = emit_wasm(&parse_module(&json_src).expect("parse")).expect("emit");
    let json_payload = format!(
        "{{\"service\":\"orders-api\",\"version\":2,\"active\":true,\"items\":[{}]}}",
        (0..300)
            .map(|i| format!(
                "{{\"id\":\"ord-{i}\",\"sku\":\"WIDGET-{i}\",\"qty\":{},\"cents\":{},\"paid\":{}}}",
                i + 1,
                (i + 1) * 450,
                i % 2 == 0
            ))
            .collect::<Vec<_>>()
            .join(",")
    );
    let json_bytes = json_payload.as_bytes();
    let j_dbg = measure_us(100, || {
        let r = run_wasm_with_bytes(
            &json_wasm,
            "validate",
            black_box(json_bytes),
            &[],
            OutputKind::Scalar,
            dbg_cfg,
        )
        .expect("json dbg");
        black_box(r.return_i64);
    });
    let j_rel = measure_us(200, || {
        let r = run_wasm_with_bytes(
            &json_wasm,
            "validate",
            black_box(json_bytes),
            &[],
            OutputKind::Scalar,
            rel_cfg,
        )
        .expect("json rel");
        black_box(r.return_i64);
    });
    let j_nat = measure_us(200, || {
        let v: serde_json::Value =
            serde_json::from_slice(black_box(json_bytes)).expect("serde_json");
        black_box(v);
    });
    print_row("json::validate (~20 KB)", j_dbg, j_rel, Some(j_nat));
}

fn bench_orders_api(root: &Path) {
    let srv_dbg = HttpPlateServer::bind(
        Some(&root.join("plates/orders_api")),
        &ServePlateConfig {
            port: 0,
            plates_root: root.join("plates"),
            release: false,
            ..ServePlateConfig::default()
        },
    )
    .expect("bind dbg");
    let srv_rel = HttpPlateServer::bind(
        Some(&root.join("plates/orders_api")),
        &ServePlateConfig {
            port: 0,
            plates_root: root.join("plates"),
            release: true,
            ..ServePlateConfig::default()
        },
    )
    .expect("bind rel");
    let h_dbg = measure_us(200, || {
        black_box(srv_dbg.dispatch_virtual("GET", "/health", b""));
    });
    let h_rel = measure_us(500, || {
        black_box(srv_rel.dispatch_virtual("GET", "/health", b""));
    });
    print_row("orders_api GET /health", h_dbg, h_rel, None);
}

fn main() {
    let root = repo_root();
    let dbg_cfg = RunConfig {
        fuel_limit: 500_000_000,
        release: false,
        ..RunConfig::default()
    };
    let rel_cfg = RunConfig {
        release: true,
        epoch_deadline_ms: None,
        ..RunConfig::default()
    };

    println!(
        "# Terrane Debug vs. Release (`--release`, OptLevel::Speed, fuel OFF) vs. Native Rust\n"
    );
    println!(
        "| {:<32} | {:>13} | {:>13} | {:>7} | {:>13} | {:>7} |",
        "Workload", "Terrane Debug", "Terrane --rel", "Speedup", "Native Rust", "vs Rust"
    );
    println!("| --- | ---: | ---: | ---: | ---: | ---: |");

    bench_lcg_mix(&dbg_cfg, &rel_cfg);
    bench_blake3(&root, &dbg_cfg, &rel_cfg);
    bench_json_validate(&root, &dbg_cfg, &rel_cfg);
    bench_orders_api(&root);
}
