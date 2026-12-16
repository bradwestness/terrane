use terrane::ir::Module;
use terrane::smt::{ObligationStatus, ProofReport, Z3Config, prove_smt_bundle};
use terrane::wasm::{generate_vcs_for_module, parse_module};

fn prove_module(module: &Module, cfg: &Z3Config) -> Result<ProofReport, String> {
    let vcs = generate_vcs_for_module(module).map_err(|e| e.to_string())?;
    prove_smt_bundle(&module.name, &vcs.smt_bundle, cfg).map_err(|e| e.to_string())
}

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

#[test]
fn z3_proves_structured_async_scope_join_race_and_catches_bugs() {
    let valid = parse_module(
        "(module async_proof
           (fn delayed_add
             (params (val x i64) (val ms i64))
             (eff async)
             (req (ge x 0))
             (req (ge ms 0))
             (ens (eq result (add x 1)))
             (ret i64)
             (body
               (do (host async.sleep_ms ms))
               (do (host async.yield))
               (ret (add x 1))))
           (fn fanout_and_race
             (params (val a i64) (val b i64))
             (eff async)
             (req (ge a 0))
             (req (ge b 0))
             (ens (ge result 1))
             (ret i64)
             (body
               (scope
                 (join
                   (let r1 (call delayed_add a 10))
                   (let r2 (call delayed_add b 20)))
                 (assert (eq (add r1 r2) (add (add a b) 2)))
                 (ret (race r1 r2))))))",
    )
    .expect("parse async_proof");
    let rep = prove_module(&valid, &Z3Config::default()).expect("prove async_proof");
    assert!(rep.all_proved, "valid async proof failed: {rep:#?}");
    assert!(rep.proved >= 4);

    // Race where one branch violates postcondition -> caught by Z3!
    let bad_race = parse_module(
        "(module bad_race
           (fn leaky_race
             (params (val x i64))
             (eff async)
             (req (ge x 0))
             (ens (ge result 10))
             (ret i64)
             (body
               (ret (race (add x 10) (sub x 5))))))",
    )
    .expect("parse bad_race");
    let rep_race = prove_module(&bad_race, &Z3Config::default()).expect("prove bad_race");
    assert!(!rep_race.all_proved);
    assert!(
        rep_race
            .obligations
            .iter()
            .any(|o| o.kind == "postcondition" && o.status == ObligationStatus::Counterexample)
    );

    // Negative sleep duration -> caught by Z3!
    let bad_sleep = parse_module(
        "(module bad_sleep
           (fn neg_sleep
             (params (val ms i64))
             (eff async)
             (ret unit)
             (body
               (do (host async.sleep_ms ms))
               (ret unit))))",
    )
    .expect("parse bad_sleep");
    let rep_sleep = prove_module(&bad_sleep, &Z3Config::default()).expect("prove bad_sleep");
    assert!(!rep_sleep.all_proved);
    assert!(
        rep_sleep
            .obligations
            .iter()
            .any(|o| o.kind == "async_sleep_non_negative"
                && o.status == ObligationStatus::Counterexample)
    );
}

#[test]
fn z3_preserves_scope_shadowing_and_merges_raced_struct_fields() {
    // Scope shadowing must not clobber outer bindings, and struct race merges field values
    let scope_and_struct = parse_module(
        "(module async_scope_shadow_and_struct
           (struct Point (field x i64) (field y i64))
           (fn shadow_preserves_outer
             (params)
             (eff async)
             (ens (eq result 10))
             (ret i64)
             (body
               (let x 10)
               (scope
                 (let x 99)
                 (assert (eq x 99)))
               (assert (eq x 10))
               (ret x)))
           (fn race_structs
             (params)
             (eff alloc async)
             (ens (ge result 1))
             (ret i64)
             (body
               (let p (race (new Point 1 2) (new Point 3 4)))
               (ret (get p x)))))",
    )
    .expect("parse scope_and_struct");
    let rep_ss = prove_module(&scope_and_struct, &Z3Config::default()).expect("prove ss");
    assert!(
        rep_ss.all_proved,
        "scope shadow / struct race failed: {rep_ss:#?}"
    );
    assert!(rep_ss.proved >= 4);
}

#[test]
fn z3_proves_old_prestate_framing_across_mut_calls_and_loops() {
    let sound_old = parse_module(
        "(module sound_old_framing
           (struct Counter (field count i64) (field tag i64))
           (fn bump
             (params (mut c Counter) (val delta i64))
             (eff)
             (req (and (ge (get c count) 0) (ge delta 0)))
             (ens (and (eq (get c count) (add (old (get c count)) delta))
                       (eq (get c tag) (old (get c tag)))))
             (ret unit)
             (body
               (set_field c count (add (get c count) delta))
               (ret unit)))
           (fn caller_ok
             (params (val n i64))
             (eff alloc)
             (req (and (ge n 0) (le n 10)))
             (ens (eq result (add n 3)))
             (ret i64)
             (body
               (let c (new Counter 0 42))
               (do (call bump c 1))
               (do (call bump c 2))
               (let_mut i 0)
               (while
                 (inv (and (ge i 0) (le i n) (eq (get c count) (add i 3)) (eq (get c tag) 42)))
                 (decreases (sub n i))
                 (lt i n)
                 (do (call bump c 1))
                 (set i (add i 1)))
               (assert (eq (get c tag) 42))
               (ret (get c count)))))",
    )
    .expect("parse sound_old");
    let rep_ok = prove_module(&sound_old, &Z3Config::default()).expect("prove sound_old");
    assert!(rep_ok.all_proved, "sound_old failed: {rep_ok:#?}");
}

#[test]
fn z3_rejects_vacuous_mut_call_and_bad_old_contracts() {
    // 1. Negative (vacuous contradiction regression): calling `mut` fn that sets `x >= 1`
    // on a struct initialized with `x == 0` MUST NOT introduce `0 == 0 && 0 >= 1` (`false`),
    // so asserting `false`, stale `x == 0`, or unframed `y == 7` MUST be rejected by Z3!
    let vacuous_regression = parse_module(
        "(module vacuous_mut_call_regression
           (struct Box (field x i64) (field y i64))
           (fn set_pos
             (params (mut b Box))
             (eff)
             (ens (ge (get b x) 1))
             (ret unit)
             (body
               (set_field b x 1)
               (ret unit)))
           (fn reject_stale_x
             (params)
             (eff alloc)
             (ret i64)
             (body
               (let b (new Box 0 7))
               (do (call set_pos b))
               (assert (eq (get b x) 0))
               (ret (get b x))))
           (fn reject_unframed_y
             (params)
             (eff alloc)
             (ret i64)
             (body
               (let b (new Box 0 7))
               (do (call set_pos b))
               (assert (eq (get b y) 7))
               (ret (get b y))))
           (fn reject_false_after_mut_call
             (params)
             (eff alloc)
             (ret i64)
             (body
               (let b (new Box 0 7))
               (do (call set_pos b))
               (assert false)
               (ret (get b x)))))",
    )
    .expect("parse vacuous_regression");
    let rep_vac =
        prove_module(&vacuous_regression, &Z3Config::default()).expect("prove vacuous_regression");
    assert!(!rep_vac.all_proved);
    let failed_asserts = rep_vac
        .obligations
        .iter()
        .filter(|o| {
            o.function.starts_with("reject_")
                && o.kind == "assert"
                && o.status == ObligationStatus::Counterexample
        })
        .count();
    assert_eq!(
        failed_asserts, 3,
        "all 3 bogus asserts (stale x==0, unframed y==7, false) must be rejected: {rep_vac:#?}"
    );

    // 3. Negative: wrong `old(...)` postcondition must fail with a counterexample.
    let bad_old = parse_module(
        "(module bad_old_post
           (struct S (field v i64))
           (fn noop_claims_inc
             (params (mut s S))
             (eff)
             (ens (eq (get s v) (add (old (get s v)) 1)))
             (ret unit)
             (body (ret unit))))",
    )
    .expect("parse bad_old");
    let rep_bad = prove_module(&bad_old, &Z3Config::default()).expect("prove bad_old");
    assert!(!rep_bad.all_proved);
    assert!(
        rep_bad
            .obligations
            .iter()
            .any(|o| o.kind == "postcondition" && o.status == ObligationStatus::Counterexample)
    );

    // 4. Static checker rejects `(old ...)` outside contracts.
    let old_in_body = parse_module(
        "(module bad_old_in_body
           (fn f (params (val x i64)) (eff) (ret i64)
             (body (ret (old x)))))",
    )
    .expect("parse bad_old_in_body");
    let check_res =
        terrane::wasm::check_module_self_hosted(&old_in_body).expect("self-hosted ir_checker runs");
    assert!(
        !check_res.ok && check_res.diag_count > 0,
        "ir_checker must reject `(old ...)` outside contracts: {check_res:#?}"
    );
}
