use std::collections::BTreeMap;
use terrane::wasm::{
    RunConfig, RuntimeError, SimHttpResponse, TypedVal, compose_components, emit_component,
    emit_wasm, is_wasm_component, parse_module, run_component_typed,
};

fn compile_to_component(src: &str) -> Vec<u8> {
    let module = parse_module(src).expect("parse module");
    let core_wasm = emit_wasm(&module).expect("emit core wasm");
    assert!(!is_wasm_component(&core_wasm));
    let comp = emit_component(&core_wasm, &module).expect("emit component");
    assert!(is_wasm_component(&comp));
    comp
}

#[test]
fn component_roundtrips_scalars_bytes_and_buf_without_tlv() {
    let comp = compile_to_component(
        "(module comp_basics
           (fn add_nums
             (params (val a i64) (val b i64))
             (eff)
             (ret i64)
             (body (ret (add a b))))
           (fn is_even
             (params (val n i64))
             (eff)
             (ret bool)
             (body (ret (eq (rem n 2) 0))))
           (fn greet
             (params (ref name bytes))
             (eff alloc)
             (ret bytes)
             (body
               (let out (alloc_bytes (add 6 (len name))))
               (store_u8 out 0 72)
               (store_u8 out 1 101)
               (store_u8 out 2 108)
               (store_u8 out 3 108)
               (store_u8 out 4 111)
               (store_u8 out 5 32)
               (copy_bytes out 6 name 0 (len name))
               (ret out)))
           (fn double_buf
             (params (ref xs buf))
             (eff alloc)
             (ret buf)
             (body
               (let n (len xs))
               (let out (alloc n))
               (let_mut i 0)
               (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)
                 (store out i (mul (load xs i) 2))
                 (set i (add i 1)))
               (ret out))))",
    );

    let r1 = run_component_typed(
        &comp,
        "add_nums",
        &[TypedVal::I64(19), TypedVal::I64(23)],
        &RunConfig::default(),
    )
    .expect("add_nums");
    assert_eq!(r1.return_val, TypedVal::I64(42));

    let r2 = run_component_typed(
        &comp,
        "is-even",
        &[TypedVal::I64(14)],
        &RunConfig::default(),
    )
    .expect("is-even");
    assert_eq!(r2.return_val, TypedVal::Bool(true));

    let r3 = run_component_typed(
        &comp,
        "greet",
        &[TypedVal::Bytes(b"WIT".to_vec())],
        &RunConfig::default(),
    )
    .expect("greet");
    assert_eq!(r3.return_val, TypedVal::Bytes(b"Hello WIT".to_vec()));

    let r4 = run_component_typed(
        &comp,
        "double_buf",
        &[TypedVal::Buf(vec![3, -5, 11])],
        &RunConfig::default(),
    )
    .expect("double_buf");
    assert_eq!(r4.return_val, TypedVal::Buf(vec![6, -10, 22]));
}

#[test]
fn component_roundtrips_pure_value_structs_and_arena_records() {
    let comp = compile_to_component(
        "(module comp_records
           (struct Counter (field value i64))
           (struct Point2D (field x i64) (field y i64))
           (struct TaggedMsg (field id i64) (field body bytes) (field active bool))
           (fn inc_counter
             (params (val c Counter) (val delta i64))
             (eff)
             (ret Counter)
             (body (ret (new Counter (add (get c value) delta)))))
           (fn shift_point
             (params (val p Point2D) (val dx i64) (val dy i64))
             (eff)
             (ret Point2D)
             (body
               (ret (new Point2D
                 (add (get p x) dx)
                 (add (get p y) dy)))))
           (fn make_msg
             (params (val m TaggedMsg))
             (eff alloc)
             (ret TaggedMsg)
             (body
               (ret (new TaggedMsg
                 (add (get m id) 1)
                 (get m body)
                 (not (get m active)))))))",
    );

    let r_counter = run_component_typed(
        &comp,
        "inc_counter",
        &[
            TypedVal::Struct {
                name: Some("Counter".to_owned()),
                fields: vec![("value".to_owned(), TypedVal::I64(7))],
            },
            TypedVal::I64(5),
        ],
        &RunConfig::default(),
    )
    .expect("inc_counter");
    assert_eq!(
        r_counter.return_val,
        TypedVal::Struct {
            name: None,
            fields: vec![("value".to_owned(), TypedVal::I64(12))],
        }
    );

    let r_point = run_component_typed(
        &comp,
        "shift_point",
        &[
            TypedVal::Struct {
                name: Some("Point2D".to_owned()),
                fields: vec![
                    ("x".to_owned(), TypedVal::I64(10)),
                    ("y".to_owned(), TypedVal::I64(-4)),
                ],
            },
            TypedVal::I64(3),
            TypedVal::I64(9),
        ],
        &RunConfig::default(),
    )
    .expect("shift_point");
    assert_eq!(
        r_point.return_val,
        TypedVal::Struct {
            name: None,
            fields: vec![
                ("x".to_owned(), TypedVal::I64(13)),
                ("y".to_owned(), TypedVal::I64(5)),
            ],
        }
    );

    let r_msg = run_component_typed(
        &comp,
        "make_msg",
        &[TypedVal::Struct {
            name: Some("TaggedMsg".to_owned()),
            fields: vec![
                ("id".to_owned(), TypedVal::I64(41)),
                ("body".to_owned(), TypedVal::Bytes(b"hello-record".to_vec())),
                ("active".to_owned(), TypedVal::Bool(false)),
            ],
        }],
        &RunConfig::default(),
    )
    .expect("make_msg");
    assert_eq!(
        r_msg.return_val,
        TypedVal::Struct {
            name: None,
            fields: vec![
                ("id".to_owned(), TypedVal::I64(42)),
                ("body".to_owned(), TypedVal::Bytes(b"hello-record".to_vec())),
                ("active".to_owned(), TypedVal::Bool(true)),
            ],
        }
    );
}

#[test]
fn component_roundtrips_unit_enums_and_payload_variants() {
    let comp = compile_to_component(
        "(module comp_enums
           (enum Color (variant Red) (variant Green) (variant Blue))
           (enum Outcome
             (variant Empty)
             (variant Score i64)
             (variant Message i64 bytes))
           (fn next_color
             (params (val c Color))
             (eff)
             (ret Color)
             (body
               (match c
                 (case (Red) (ret (make Color Red)))
                 (case (Green) (ret (make Color Blue)))
                 (case (Blue) (ret (make Color Green))))))
           (fn bump_outcome
             (params (val o Outcome))
             (eff alloc)
             (ret Outcome)
             (body
               (match o
                 (case (Empty) (ret (make Outcome Score 1)))
                 (case (Score p) (ret (make Outcome Score (add p 10))))
                 (case (Message code text)
                   (ret (make Outcome Message (add code 1) text)))))))",
    );

    let r_enum = run_component_typed(
        &comp,
        "next_color",
        &[TypedVal::Enum {
            variant: "Green".to_owned(),
            fields: vec![],
        }],
        &RunConfig::default(),
    )
    .expect("next_color");
    assert_eq!(
        r_enum.return_val,
        TypedVal::Enum {
            variant: "blue".to_owned(),
            fields: vec![],
        }
    );

    let r_score = run_component_typed(
        &comp,
        "bump_outcome",
        &[TypedVal::Enum {
            variant: "Score".to_owned(),
            fields: vec![TypedVal::I64(32)],
        }],
        &RunConfig::default(),
    )
    .expect("bump_outcome score");
    assert_eq!(
        r_score.return_val,
        TypedVal::Enum {
            variant: "score".to_owned(),
            fields: vec![TypedVal::I64(42)],
        }
    );

    let r_msg = run_component_typed(
        &comp,
        "bump_outcome",
        &[TypedVal::Enum {
            variant: "Message".to_owned(),
            fields: vec![TypedVal::I64(200), TypedVal::Bytes(b"ok-variant".to_vec())],
        }],
        &RunConfig::default(),
    )
    .expect("bump_outcome message");
    assert_eq!(
        r_msg.return_val,
        TypedVal::Enum {
            variant: "message".to_owned(),
            fields: vec![TypedVal::I64(201), TypedVal::Bytes(b"ok-variant".to_vec()),],
        }
    );
}

#[test]
fn component_enforces_typed_wit_capabilities_and_virtualized_host_io_fs_http_db() {
    let comp = compile_to_component(
        "(module comp_caps
           (fn run_caps
             (params (ref key bytes))
             (eff alloc io clock fs http db)
             (ret bytes)
             (body
               (let t (clock.now))
               (io.write_i64 t)
               (io.write_bytes \"comp-io:\")
               (let ok_w (host fs.write_bytes \"note.txt\" key))
               (let fdata (host fs.read_bytes \"note.txt\"))
               (let ok_db (host db.put key fdata))
               (let hresp (host http.get \"https://api.example.com/v1\"))
               (if (and ok_w ok_db)
                 (then (ret hresp))
                 (else (ret fdata))))))",
    );

    let denied = run_component_typed(
        &comp,
        "run_caps",
        &[TypedVal::Bytes(b"k1".to_vec())],
        &RunConfig {
            allowed_effects_mask: Some(0),
            ..RunConfig::default()
        },
    );
    assert!(
        matches!(denied, Err(RuntimeError::CapabilityDenied { .. })),
        "expected CapabilityDenied, got {denied:?}"
    );

    let mut http_routes = BTreeMap::new();
    http_routes.insert(
        "https://api.example.com/v1".to_owned(),
        SimHttpResponse {
            status: 200,
            body: b"from-wit-http".to_vec(),
            latency_ms: 0,
        },
    );
    let cfg = RunConfig {
        start_clock: 1_700_000_000,
        allowed_effects_mask: Some(2 | 4 | 32 | 64 | 128),
        http_routes,
        ..RunConfig::default()
    };
    let res = run_component_typed(&comp, "run_caps", &[TypedVal::Bytes(b"k1".to_vec())], &cfg)
        .expect("run_caps");
    assert_eq!(res.return_val, TypedVal::Bytes(b"from-wit-http".to_vec()));
    assert_eq!(res.io_log, vec![1_700_000_000]);
    assert_eq!(res.stdout, "comp-io:");
    assert_eq!(res.fs_files.get("note.txt"), Some(&b"k1".to_vec()));
    assert_eq!(res.db_entries.get("k1"), Some(&b"k1".to_vec()));
    assert_eq!(res.http_requests, 1);
}

#[test]
fn compose_components_virtualizes_capabilities_with_isolated_provider_component() {
    let clock_provider = compile_to_component(
        "(module fake_clock
           (fn clock_now
             (params)
             (eff)
             (ret i64)
             (body (ret 999000))))",
    );

    let consumer = compile_to_component(
        "(module timestamp_logger
           (fn log_stamp
             (params (val bonus i64))
             (eff io clock)
             (ret i64)
             (body
               (let now (clock.now))
               (let total (add now bonus))
               (io.write_i64 total)
               (ret total))))",
    );

    let composed =
        compose_components(&consumer, &[("fake-clock", &clock_provider)]).expect("compose");
    assert!(is_wasm_component(&composed));

    let res = run_component_typed(
        &composed,
        "log-stamp",
        &[TypedVal::I64(42)],
        &RunConfig {
            allowed_effects_mask: Some(2),
            ..RunConfig::default()
        },
    )
    .expect("run composed component without clock capability");
    assert_eq!(res.return_val, TypedVal::I64(999_042));
    assert_eq!(res.io_log, vec![999_042]);
}

#[test]
fn compose_components_supports_polyglot_and_diamond_isolated_memory_providers() {
    let consumer = compile_to_component(
        "(module diamond_app
           (fn pipeline
             (params (ref input bytes))
             (eff alloc fs http)
             (ret bytes)
             (body
               (let step1 (host fs.read_bytes input))
               (let step2 (host http.get step1))
               (ret step2))))",
    );

    let p1 = compile_to_component(
        "(module p_v1
           (fn fs_read_bytes
             (params (ref path bytes))
             (eff alloc)
             (ret bytes)
             (body
               (let out (alloc_bytes (add 3 (len path))))
               (store_u8 out 0 118)
               (store_u8 out 1 49)
               (store_u8 out 2 58)
               (copy_bytes out 3 path 0 (len path))
               (ret out))))",
    );
    let p2 = compile_to_component(
        "(module p_v2
           (fn http_get
             (params (ref url bytes))
             (eff alloc)
             (ret bytes)
             (body
               (let out (alloc_bytes (add 3 (len url))))
               (store_u8 out 0 118)
               (store_u8 out 1 50)
               (store_u8 out 2 58)
               (copy_bytes out 3 url 0 (len url))
               (ret out))))",
    );

    let composed =
        compose_components(&consumer, &[("v1", &p1), ("v2", &p2)]).expect("compose diamond");
    let res = run_component_typed(
        &composed,
        "pipeline",
        &[TypedVal::Bytes(b"payload".to_vec())],
        &RunConfig {
            allowed_effects_mask: Some(0),
            ..RunConfig::default()
        },
    )
    .expect("run composed pure pipeline across 3 isolated linear memories");
    assert_eq!(res.return_val, TypedVal::Bytes(b"v2:v1:payload".to_vec()));
}

#[test]
fn real_terrane_plates_emit_and_execute_as_typed_components_and_aot() {
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let order_src = std::fs::read_to_string(repo_root.join("plates/examples/.trn/order_fsm.trn"))
        .expect("read order_fsm.trn");
    let order_comp = compile_to_component(&order_src);
    let r = run_component_typed(
        &order_comp,
        "step_order",
        &[
            TypedVal::Enum {
                variant: "Pending".to_owned(),
                fields: vec![],
            },
            TypedVal::Enum {
                variant: "Authorize".to_owned(),
                fields: vec![],
            },
        ],
        &RunConfig::default(),
    )
    .expect("order_fsm component step_order");
    assert_eq!(
        r.return_val,
        TypedVal::Enum {
            variant: "applied".to_owned(),
            fields: vec![TypedVal::Enum {
                variant: "authorized".to_owned(),
                fields: vec![],
            }],
        }
    );

    let geom_src = std::fs::read_to_string(repo_root.join("plates/examples/.trn/geometry.trn"))
        .expect("read geometry.trn");
    let geom_comp = compile_to_component(&geom_src);
    let r_cat = run_component_typed(
        &geom_comp,
        "concat-bytes",
        &[
            TypedVal::Bytes(b"terrane-".to_vec()),
            TypedVal::Bytes(b"component".to_vec()),
        ],
        &RunConfig::default(),
    )
    .expect("geometry component concat-bytes");
    assert_eq!(
        r_cat.return_val,
        TypedVal::Bytes(b"terrane-component".to_vec())
    );

    let aot_bytes = terrane::wasm::precompile_component_aot(&geom_comp, true)
        .expect("precompile component aot");
    assert!(
        aot_bytes.len() > 256,
        "expected non-empty Cranelift AOT component artifact"
    );
}

fn unique_tmp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "terrane_{tag}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&dir).expect("mkdir tmp");
    dir
}

#[test]
fn cli_build_and_run_greeter_component_end_to_end() {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let tmp = unique_tmp_dir("comp_greeter");
    let greeter_wasm = tmp.join("greeter.component.wasm");
    let build_out = std::process::Command::new(bin)
        .current_dir(&repo_root)
        .args(["build", "greeter", "--component", "-o"])
        .arg(&greeter_wasm)
        .output()
        .expect("run terrane build --component");
    assert!(
        build_out.status.success(),
        "build --component failed: {}",
        String::from_utf8_lossy(&build_out.stderr)
    );
    let greeter_bytes = std::fs::read(&greeter_wasm).expect("read greeter component");
    assert!(is_wasm_component(&greeter_bytes));

    let run_greeter = std::process::Command::new(bin)
        .current_dir(&repo_root)
        .args(["run"])
        .arg(&greeter_wasm)
        .args(["--", "Alice"])
        .output()
        .expect("run greeter component");
    assert!(
        run_greeter.status.success(),
        "run greeter component failed: {}",
        String::from_utf8_lossy(&run_greeter.stderr)
    );
    let greeter_stdout = String::from_utf8_lossy(&run_greeter.stdout);
    assert!(
        greeter_stdout.contains("Hello, Alice!"),
        "expected greeting in stdout, got: {greeter_stdout}"
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn cli_emit_compose_and_run_component_end_to_end() {
    let bin = env!("CARGO_BIN_EXE_terrane");
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let tmp = unique_tmp_dir("comp_compose");
    let prov_trn = tmp.join("clock.trn");
    let app_trn = tmp.join("app.trn");
    let prov_wasm = tmp.join("clock.wasm");
    let app_wasm = tmp.join("app.wasm");
    let composed_wasm = tmp.join("composed.wasm");
    std::fs::write(
        &prov_trn,
        "(module fake_clock (fn clock_now (params) (eff) (ret i64) (body (ret 500000))))",
    )
    .expect("write clock.trn");
    std::fs::write(
        &app_trn,
        "(module app (fn stamp (params (val x i64)) (eff io clock) (ret i64) (body (let v (add (clock.now) x)) (io.write_i64 v) (ret v))))",
    )
    .expect("write app.trn");

    for (src, dst) in [(&prov_trn, &prov_wasm), (&app_trn, &app_wasm)] {
        let out = std::process::Command::new(bin)
            .current_dir(&repo_root)
            .args(["emit"])
            .arg(src)
            .args(["--component", "-o"])
            .arg(dst)
            .output()
            .expect("emit component");
        assert!(
            out.status.success(),
            "emit --component failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let compose_out = std::process::Command::new(bin)
        .current_dir(&repo_root)
        .args(["plate", "compose"])
        .arg(&app_wasm)
        .arg(format!("--dep=clock={}", prov_wasm.display()))
        .args(["-o"])
        .arg(&composed_wasm)
        .arg("--json")
        .output()
        .expect("plate compose");
    assert!(
        compose_out.status.success(),
        "plate compose failed: {}",
        String::from_utf8_lossy(&compose_out.stderr)
    );
    let compose_json: serde_json::Value =
        serde_json::from_slice(&compose_out.stdout).expect("parse compose json");
    assert!(compose_json["bytes"].as_u64().unwrap_or(0) > 100);

    let run_comp = std::process::Command::new(bin)
        .current_dir(&repo_root)
        .args(["run"])
        .arg(&composed_wasm)
        .args(["--fn", "stamp", "--args", "23", "--json"])
        .output()
        .expect("run composed.wasm");
    assert!(
        run_comp.status.success(),
        "run composed.wasm failed: {}",
        String::from_utf8_lossy(&run_comp.stderr)
    );
    let run_json: serde_json::Value =
        serde_json::from_slice(&run_comp.stdout).expect("parse run json");
    assert_eq!(run_json["return_val"]["I64"], 500_023);
    assert_eq!(run_json["io_log"], serde_json::json!([500_023]));

    let _ = std::fs::remove_dir_all(&tmp);
}
