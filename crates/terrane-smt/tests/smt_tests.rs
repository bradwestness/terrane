use terrane_ir::parse_module;
use terrane_smt::{ObligationStatus, Z3Config, prove_module};

#[test]
fn z3_proves_valid_clamp_add_contract() {
    let m = parse_module(
        "(module clamp
           (fn clamp_add
             (params (val a i64) (val b i64) (val max i64))
             (eff)
             (req (and (ge a 0) (ge b 0) (gt max 0) (le a max) (le b max)))
             (ens (and (ge result 0) (le result max)))
             (ret i64)
             (body
               (let sum (add a b))
               (if (gt sum max)
                 (then (ret max))
                 (else (ret sum))))))",
    )
    .expect("parse");

    let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
    assert!(report.all_proved, "expected proof, got: {report:?}");
    assert_eq!(report.proved, 2);
}

#[test]
fn z3_returns_counterexample_for_buggy_postcondition() {
    let m = parse_module(
        "(module buggy
           (fn bad_abs
             (params (val x i64))
             (eff)
             (ens (ge result 0))
             (ret i64)
             (body (ret x))))",
    )
    .expect("parse");

    let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
    assert!(!report.all_proved);
    assert_eq!(
        report.obligations[0].status,
        ObligationStatus::Counterexample
    );
    let ce = report.obligations[0]
        .counterexample
        .as_ref()
        .expect("counterexample model");
    let x_val: i64 = ce["x"].parse().expect("integer witness");
    assert!(x_val < 0);
}

#[test]
fn z3_catches_unchecked_division_by_zero() {
    let m = parse_module(
        "(module div0
           (fn unsafe_div
             (params (val a i64) (val b i64))
             (eff)
             (ret i64)
             (body (ret (div a b)))))",
    )
    .expect("parse");

    let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
    assert!(!report.all_proved);
    assert_eq!(report.obligations[0].kind, "div_non_zero");
    let ce = report.obligations[0].counterexample.as_ref().expect("ce");
    assert_eq!(ce.get("b").map(String::as_str), Some("0"));
}

#[test]
fn z3_preserves_branch_callee_postcondition_across_if_merge() {
    let m = parse_module(
        "(module branch_merge
           (fn bounded
             (params (val x i64) (val limit i64))
             (eff)
             (req (ge limit 0))
             (ens (and (ge result 0) (le result limit)))
             (ret i64)
             (body
               (if (lt x 0) (then (ret 0)))
               (if (gt x limit) (then (ret limit)))
               (ret x)))
           (fn caller
             (params (val flag bool) (val x i64) (val limit i64))
             (eff)
             (req (ge limit 0))
             (ens (and (ge result 0) (le result limit)))
             (ret i64)
             (body
               (let_mut v 0)
               (if flag
                 (then (set v (call bounded x limit)))
                 (else (set v 0)))
               (ret v))))",
    )
    .expect("parse");

    let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
    assert!(
        report.all_proved,
        "branch postcondition should survive merge_states: {report:#?}"
    );
}

#[test]
fn z3_proves_struct_fields_and_set_field() {
    let m = parse_module(
        "(module geom
           (struct Point (field x i64) (field y i64))
           (fn shift_and_sum
             (params (val dx i64) (val dy i64))
             (eff alloc)
             (req (and (ge dx 0) (ge dy 0)))
             (ens (eq result (add dx dy)))
             (ret i64)
             (body
               (let p (new Point 0 0))
               (set_field p x dx)
               (set_field p y dy)
               (ret (add (get p x) (get p y))))))",
    )
    .expect("parse");

    let report = prove_module(&m, &Z3Config::default()).expect("z3 prove");
    assert!(report.all_proved, "expected struct proof, got: {report:#?}");
    assert_eq!(report.proved, 1);
}

#[test]
fn z3_proves_valid_copy_bytes_and_catches_oob() {
    let valid = parse_module(
        "(module copy_ok
           (fn concat
             (params (ref a bytes) (ref b bytes))
             (eff alloc)
             (ens (eq (len result) (add (len a) (len b))))
             (ret bytes)
             (body
               (let la (len a))
               (let lb (len b))
               (let out (alloc_bytes (add la lb)))
               (copy_bytes out 0 a 0 la)
               (copy_bytes out la b 0 lb)
               (ret out))))",
    )
    .expect("parse");
    let ok_report = prove_module(&valid, &Z3Config::default()).expect("z3 prove");
    assert!(ok_report.all_proved, "expected proof, got: {ok_report:#?}");

    let oob = parse_module(
        "(module copy_bad
           (fn bad_copy
             (params (ref a bytes))
             (eff alloc)
             (ret bytes)
             (body
               (let out (alloc_bytes (len a)))
               (copy_bytes out 1 a 0 (len a))
               (ret out))))",
    )
    .expect("parse");
    let bad_report = prove_module(&oob, &Z3Config::default()).expect("z3 prove");
    assert!(!bad_report.all_proved);
    assert!(
        bad_report
            .obligations
            .iter()
            .any(|o| o.kind == "copy_bytes_bounds" && o.status == ObligationStatus::Counterexample),
        "expected copy_bytes_bounds counterexample, got: {bad_report:#?}"
    );
}

#[test]
fn z3_proves_unit_and_payload_enum_tags_and_match_narrowing() {
    let valid = parse_module(
        "(module enum_proof
           (enum State (variant Pending) (variant Paid) (variant Shipped))
           (enum Res (variant Ok i64) (variant Err i64))
           (fn advance
             (params (val s State))
             (eff)
             (ens (and (ge (tag result) 1) (le (tag result) 2)))
             (ret State)
             (body
               (match s
                 (case (Pending) (ret (make State Paid)))
                 (case (Paid) (ret (make State Shipped)))
                 (case (Shipped) (ret (make State Shipped))))))
           (fn safe_div_unwrap
             (params (val a i64) (val b i64))
             (eff alloc)
             (req (and (ge a 0) (ge b 0)))
             (ens (ge result 0))
             (ret i64)
             (body
               (let_mut r (make Res Err 1))
               (if (gt b 0)
                 (then (set r (make Res Ok (div a b)))))
               (match r
                 (case (Ok v) (ret v))
                 (case (Err _) (ret 0))))))",
    )
    .expect("parse valid enum proof");
    let rep = prove_module(&valid, &Z3Config::default()).expect("prove valid enum");
    assert!(rep.all_proved, "expected all proved: {rep:#?}");
    assert!(rep.proved >= 4);

    // Buggy match postcondition caught by Z3
    let buggy = parse_module(
        "(module enum_bug
           (enum State (variant Pending) (variant Paid))
           (fn bad
             (params (val s State))
             (eff)
             (ens (is result Paid))
             (ret State)
             (body (ret s))))",
    )
    .expect("parse buggy enum");
    let bad_rep = prove_module(&buggy, &Z3Config::default()).expect("prove buggy enum");
    assert!(!bad_rep.all_proved);
    assert!(
        bad_rep
            .obligations
            .iter()
            .any(|o| o.status == ObligationStatus::Counterexample),
        "expected counterexample for bad enum contract, got: {bad_rep:#?}"
    );
}

#[test]
fn z3_handles_heterogeneous_variant_sorts_and_post_match_enum_merge() {
    let hetero = parse_module(
        "(module hetero_enum
           (enum Phase (variant A) (variant B))
           (enum Val (variant Num i64) (variant Flag bool) (variant Real f64))
           (fn inspect
             (params (ref v Val))
             (eff)
             (ens (ge result 0))
             (ret i64)
             (body
               (match v
                 (case (Num n) (ret (select (ge n 0) n (sub 0 n))))
                 (case (Flag b) (if b (then (ret 1)) (else (ret 0))))
                 (case (Real _) (ret 2)))))
           (fn merge_after_match
             (params (val p Phase))
             (eff alloc)
             (ens (is result Num))
             (ret Val)
             (body
               (let_mut out (make Val Flag false))
               (match p
                 (case (A) (set out (make Val Num 10)))
                 (case (B) (set out (make Val Num 20))))
               (assert (is out Num))
               (ret out))))",
    )
    .expect("parse hetero");
    let rep = prove_module(&hetero, &Z3Config::default()).expect("prove hetero");
    assert!(rep.all_proved, "heterogeneous enum proof failed: {rep:#?}");
    assert!(rep.proved >= 3);
}
