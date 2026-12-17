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

#[test]
fn z3_preserves_lazy_blen_and_enum_domain_axioms_across_branches() {
    // Positive: a pre-`if` / pre-`while` buffer returned from a helper (no eager `blen`
    // entry) whose length is first initialized inside an `if`, `while`, or short-circuit
    // `and` MUST retain `len(b) >= 0` unconditionally on sibling and post-control-flow paths.
    // Same for lazily initialized enum tag domain bounds `[0, variants)`.
    let ok_mod = parse_module(
        "(module lazy_domain_axioms_ok
           (enum Color (variant Red) (variant Green) (variant Blue))
           (fn mk_bytes
             (params (val seed i64))
             (eff alloc)
             (ret bytes)
             (body
               (if (gt seed 0)
                 (then (ret (alloc_bytes 4)))
                 (else (ret (alloc_bytes 0))))))
           (fn mk_color
             (params (val k i64))
             (eff)
             (ret Color)
             (body
               (if (eq k 0)
                 (then (ret (make Color Red)))
                 (else (ret (make Color Blue))))))
           (fn take_nonneg
             (params (val n i64))
             (eff)
             (req (ge n 0))
             (ens (ge result 0))
             (ret i64)
             (body (ret n)))
           (fn after_if_branch
             (params (val flag bool) (val seed i64))
             (eff alloc)
             (ens (ge result 0))
             (ret i64)
             (body
               (let b (call mk_bytes seed))
               (let_mut cur b)
               (if flag
                 (then
                   (let _n (len b))
                   (set cur (alloc_bytes 2))))
               (ret (call take_nonneg (len cur)))))
           (fn after_while_and_short_circuit
             (params (val flag bool) (val seed i64))
             (eff alloc)
             (ens (ge result 0))
             (ret i64)
             (body
               (let b1 (call mk_bytes seed))
               (let b2 (call mk_bytes seed))
               (let c (call mk_color seed))
               (let _sc (and flag (ge (len b1) 0)))
               (if flag
                 (then
                   (let _t (tag c))))
               (let_mut i 0)
               (while
                 (inv (and (ge i 0) (le i 1)))
                 (decreases (sub 1 i))
                 (lt i 1)
                 (let _l2 (len b2))
                 (set i (add i 1)))
               (assert (and (ge (tag c) 0) (lt (tag c) 3)))
               (ret (add (call take_nonneg (len b1)) (call take_nonneg (len b2)))))))",
    )
    .expect("parse lazy_domain_axioms_ok");
    let rep_ok = prove_module(&ok_mod, &Z3Config::default()).expect("prove lazy_domain_axioms_ok");
    assert!(
        rep_ok.all_proved,
        "lazy domain axioms must survive if/while/short-circuit scopes: {rep_ok:#?}"
    );
}

#[test]
fn z3_rejects_bogus_claims_on_lazy_blen_and_enum_domains() {
    // Negative: stronger claims (`len(b) > 0`, `tag(c) < 2`) MUST still be rejected.
    let bad_mod = parse_module(
        "(module lazy_domain_axioms_bad
           (enum Color (variant Red) (variant Green) (variant Blue))
           (fn mk_bytes
             (params (val seed i64))
             (eff alloc)
             (ret bytes)
             (body
               (if (gt seed 0)
                 (then (ret (alloc_bytes 4)))
                 (else (ret (alloc_bytes 0))))))
           (fn mk_color
             (params (val k i64))
             (eff)
             (ret Color)
             (body
               (if (eq k 0)
                 (then (ret (make Color Red)))
                 (else (ret (make Color Blue))))))
           (fn reject_gt_zero
             (params (val flag bool) (val seed i64))
             (eff alloc)
             (ret i64)
             (body
               (let b (call mk_bytes seed))
               (if flag (then (let _n (len b))))
               (assert (gt (len b) 0))
               (ret (len b))))
           (fn reject_tag_lt_two
             (params (val flag bool) (val seed i64))
             (eff)
             (ret i64)
             (body
               (let c (call mk_color seed))
               (if flag (then (let _t (tag c))))
               (assert (lt (tag c) 2))
               (ret (tag c)))))",
    )
    .expect("parse lazy_domain_axioms_bad");
    let rep_bad =
        prove_module(&bad_mod, &Z3Config::default()).expect("prove lazy_domain_axioms_bad");
    assert!(!rep_bad.all_proved);
    let bad_asserts = rep_bad
        .obligations
        .iter()
        .filter(|o| {
            o.function.starts_with("reject_")
                && o.kind == "assert"
                && o.status == ObligationStatus::Counterexample
        })
        .count();
    assert_eq!(
        bad_asserts, 2,
        "both bogus post-branch assertions must produce Counterexample: {rep_bad:#?}"
    );
}

#[test]
fn z3_merges_mutated_struct_buffer_field_lengths_across_if_else() {
    let ok_mod = parse_module(
        "(module struct_blen_phi_ok
           (struct BufBox (field n i64) (field data bytes))
           (fn resize_if_else
             (params (val flag bool))
             (eff alloc)
             (ens (ge result 8))
             (ret i64)
             (body
               (let b (new BufBox 0 (alloc_bytes 4)))
               (if flag
                 (then
                   (set_field b n 8)
                   (set_field b data (alloc_bytes 8)))
                 (else
                   (set_field b n 16)
                   (set_field b data (alloc_bytes 16))))
               (assert (eq (len (get b data)) (get b n)))
               (ret (len (get b data))))))",
    )
    .expect("parse struct_blen_phi_ok");
    let rep_ok = prove_module(&ok_mod, &Z3Config::default()).expect("prove struct_blen_phi_ok");
    assert!(
        rep_ok.all_proved,
        "mutated struct buffer field length must merge cleanly across if/else: {rep_ok:#?}"
    );

    let bad_mod = parse_module(
        "(module struct_blen_phi_bad
           (struct BufBox (field n i64) (field data bytes))
           (fn reject_too_strong
             (params (val flag bool))
             (eff alloc)
             (ret i64)
             (body
               (let b (new BufBox 0 (alloc_bytes 4)))
               (if flag
                 (then (set_field b data (alloc_bytes 8)))
                 (else (set_field b data (alloc_bytes 16))))
               (assert (ge (len (get b data)) 12))
               (ret (len (get b data))))))",
    )
    .expect("parse struct_blen_phi_bad");
    let rep_bad = prove_module(&bad_mod, &Z3Config::default()).expect("prove struct_blen_phi_bad");
    assert!(!rep_bad.all_proved);
    assert!(
        rep_bad.obligations.iter().any(|o| {
            o.function == "reject_too_strong"
                && o.kind == "assert"
                && o.status == ObligationStatus::Counterexample
        }),
        "ge 12 must fail when then-branch allocates 8 bytes: {rep_bad:#?}"
    );
}

#[test]
fn z3_reclaims_dead_early_return_branch_struct_mutations() {
    let ok_mod = parse_module(
        "(module dead_branch_reclaim_ok
           (struct BufBox (field n i64) (field data bytes))
           (fn clobber_box
             (params (mut b BufBox))
             (eff alloc)
             (ens (ge (get b n) 0))
             (ret unit)
             (body
               (set_field b n 99)
               (set_field b data (alloc_bytes 1))
               (ret unit)))
           (fn early_return_preserves_pre_state
             (params (val bail bool))
             (eff alloc)
             (ens (eq result 10))
             (ret i64)
             (body
               (let b (new BufBox 10 (alloc_bytes 10)))
               (if bail
                 (then
                   (do (call clobber_box b))
                   (ret 10)))
               (assert (eq (get b n) 10))
               (assert (eq (len (get b data)) 10))
               (ret (len (get b data))))))",
    )
    .expect("parse dead_branch_reclaim_ok");
    let rep_ok = prove_module(&ok_mod, &Z3Config::default()).expect("prove dead_branch_reclaim_ok");
    assert!(
        rep_ok.all_proved,
        "dead early-return branch mutations must not pollute live continuation: {rep_ok:#?}"
    );

    let bad_mod = parse_module(
        "(module dead_branch_reclaim_bad
           (struct BufBox (field n i64) (field data bytes))
           (fn reject_bogus_after_dead_branch
             (params (val bail bool))
             (eff alloc)
             (ret i64)
             (body
               (let b (new BufBox 10 (alloc_bytes 10)))
               (if bail
                 (then
                   (set_field b n 99)
                   (ret 99)))
               (assert (eq (get b n) 99))
               (ret (get b n)))))",
    )
    .expect("parse dead_branch_reclaim_bad");
    let rep_bad =
        prove_module(&bad_mod, &Z3Config::default()).expect("prove dead_branch_reclaim_bad");
    assert!(!rep_bad.all_proved);
    assert!(
        rep_bad.obligations.iter().any(|o| {
            o.function == "reject_bogus_after_dead_branch"
                && o.kind == "assert"
                && o.status == ObligationStatus::Counterexample
        }),
        "post-if code must see original b.n == 10, not dead-branch 99: {rep_bad:#?}"
    );
}

#[test]
fn z3_proves_nested_bitwise_laws_and_rejects_false_claims_in_checked_mode() {
    let ok_mod = parse_module(
        "(module bitwise_checked_ok
           (fn mask_idempotent
             (params (val n i64) (val mask i64))
             (eff)
             (ens (eq (band result mask) result))
             (ret i64)
             (body (ret (band n mask))))
           (fn de_morgan
             (params (val a i64) (val b i64))
             (eff)
             (ens (eq result (band (bxor a -1) (bxor b -1))))
             (ret i64)
             (body (ret (bxor (bor a b) -1))))
           (fn xor_roundtrip_masked
             (params (val a i64) (val k i64))
             (eff)
             (ens (eq (bxor result k) (band a 255)))
             (ret i64)
             (body (ret (bxor (band a 255) k)))))",
    )
    .expect("parse bitwise_checked_ok");
    let rep_ok = prove_module(&ok_mod, &Z3Config::default()).expect("prove bitwise_checked_ok");
    assert!(
        rep_ok.all_proved,
        "nested bitwise laws must prove in Checked mode via bijective s64_of_bv cancellation: {rep_ok:#?}"
    );

    let bad_mod = parse_module(
        "(module bitwise_checked_bad
           (fn bad_mask
             (params (val a i64) (val b i64))
             (eff)
             (ens (eq (bor a b) (band a b)))
             (ret i64)
             (body (ret (band a b)))))",
    )
    .expect("parse bitwise_checked_bad");
    let rep_bad = prove_module(&bad_mod, &Z3Config::default()).expect("prove bitwise_checked_bad");
    assert!(!rep_bad.all_proved);
    assert!(
        rep_bad
            .obligations
            .iter()
            .any(|o| o.function == "bad_mask" && o.status == ObligationStatus::Counterexample),
        "false bitwise equality must produce a counterexample in Checked mode: {rep_bad:#?}"
    );
}

#[test]
fn verify_labels_solver_unknown_timeout_explicitly() {
    use terrane::spec::{VerifyConfig, parse_markdown_spec, verify_module_against_spec};

    assert_eq!(
        ObligationStatus::Unknown.failure_label(),
        "failed (solver timeout/unknown)"
    );
    assert_eq!(ObligationStatus::Counterexample.failure_label(), "failed");

    let spec = parse_markdown_spec(
        "# nonlinear_timeout_test

## Permissions
- Only: `pure`

## Limits
- Overflow: checked

## Behavior

### `hard(x: int, y: int, z: int) -> int`

Triggers an undecidable / nonlinear solver timeout under a tiny timeout budget.

- Given `x >= 2 and y >= 2 and z >= 2 and x <= 100000 and y <= 100000 and z <= 100000`
- Returns `result >= 0`
",
    )
    .expect("parse spec");
    // Unprovable nonlinear Diophantine-like arithmetic with a 1ms Z3 timeout yields `Unknown`.
    let module = parse_module(
        "(module nonlinear_timeout_test
           (fn hard
             (params (val x i64) (val y i64) (val z i64))
             (eff)
             (ret i64)
             (body
               (let a (mul (mul x x) x))
               (let b (mul (mul y y) y))
               (let c (mul (mul z z) z))
               (ret (sub (add a b) c)))))",
    )
    .expect("parse module");
    let cfg = VerifyConfig {
        z3: Z3Config {
            timeout_ms: 1,
            ..Z3Config::default()
        },
        ..VerifyConfig::default()
    };
    let report = verify_module_against_spec(&spec, &module, &cfg);
    assert!(!report.passed);
    let has_unknown_or_ce = report.failures.iter().any(|f| {
        f.stage == "proof"
            && (f.message.contains("failed (solver timeout/unknown)") || f.witness.is_some())
    });
    assert!(
        has_unknown_or_ce,
        "proof failures must either include a witness or explicitly say 'failed (solver timeout/unknown)': {:#?}",
        report.failures
    );
}

#[test]
fn smt_bundle_error_sentinel_and_truncated_query_fail_closed() {
    let err = prove_smt_bundle(
        "overflow_mod",
        ";@@ERROR smt_vcgen string pool capacity exceeded; decompose large functions\n",
        &Z3Config::default(),
    )
    .expect_err("expected ;@@ERROR sentinel to fail closed");
    let msg = err.to_string();
    assert!(
        msg.contains("string pool capacity exceeded"),
        "expected overflow message, got: {msg}"
    );

    let trunc = prove_smt_bundle(
        "truncated_mod",
        ";@@QUERY big_fn|ens|42:7|\n(set-logic ALL)\n(assert (not true))\n",
        &Z3Config::default(),
    )
    .expect_err("expected query missing (check-sat) to fail closed");
    let trunc_msg = trunc.to_string();
    assert!(
        trunc_msg.contains("truncated SMT-LIB2 script") && trunc_msg.contains("big_fn"),
        "expected explicit truncation diagnostic naming big_fn, got: {trunc_msg}"
    );
}

#[test]
fn context_struct_mut_field_passing_proves_framing_executes_and_rejects_stale_reads() {
    let ok_src = "
(module ctx_mut_field_ok
  (struct Counter
    (field n i64))
  (struct Ctx
    (field ctr Counter)
    (field tag i64))

  (fn bump
    (params (mut c Counter) (val delta i64))
    (eff)
    (req (and (ge (get c n) 0) (le (get c n) 100000) (ge delta 0) (le delta 1000)))
    (ens (eq (get c n) (add (old (get c n)) delta)))
    (ret unit)
    (body
      (set_field c n (add (get c n) delta))
      (ret unit)))

  (fn step_and_loop
    (params (val init_n i64) (val tag0 i64) (val steps i64))
    (eff alloc)
    (req (and (ge init_n 0) (le init_n 1000) (ge steps 0) (le steps 20) (ge tag0 0) (le tag0 1000)))
    (ens (eq result (add (add init_n 5) (add steps tag0))))
    (ret i64)
    (body
      (let c (new Counter init_n))
      (let ctx (new Ctx c tag0))
      (do (call bump (get ctx ctr) 5))
      (assert (eq (get (get ctx ctr) n) (add init_n 5)))
      (assert (eq (get ctx tag) tag0))
      (let_mut i 0)
      (while
        (inv (and (ge i 0) (le i steps) (eq (get (get ctx ctr) n) (add (add init_n 5) i))))
        (decreases (sub steps i))
        (lt i steps)
        (do (call bump (get ctx ctr) 1))
        (set i (add i 1)))
      (assert (eq (get ctx tag) tag0))
      (ret (add (get (get ctx ctr) n) (get ctx tag))))))";
    let ok_mod = parse_module(ok_src).expect("parse ok_mod");
    let rep_ok = prove_module(&ok_mod, &Z3Config::default()).expect("prove ok_mod");
    assert!(
        rep_ok.all_proved,
        "context-struct mut field passing must prove cleanly: {rep_ok:#?}"
    );

    // Execute emitted Wasm to verify runtime behavior matches Z3 proof.
    let wasm = terrane::wasm::emit_wasm(&ok_mod).expect("emit wasm");
    let run = terrane::wasm::run_wasm(
        &wasm,
        "step_and_loop",
        &[10, 7, 4],
        &terrane::wasm::RunConfig::default(),
    )
    .expect("run step_and_loop");
    assert_eq!(run.return_value.as_deref(), Some("26"));
}

#[test]
fn context_struct_mut_field_passing_rejects_stale_call_and_loop_havoc() {
    // Negative 1: stale pre-call field assertion MUST be rejected.
    let stale_call_src = "
(module ctx_mut_field_stale
  (struct Counter (field n i64))
  (struct Ctx (field ctr Counter) (field tag i64))
  (fn bump
    (params (mut c Counter) (val delta i64))
    (eff)
    (req (and (ge (get c n) 0) (le (get c n) 1000) (ge delta 1) (le delta 10)))
    (ens (eq (get c n) (add (old (get c n)) delta)))
    (ret unit)
    (body (set_field c n (add (get c n) delta)) (ret unit)))
  (fn bad_stale
    (params (val n0 i64))
    (eff alloc)
    (req (and (ge n0 0) (le n0 100)))
    (ret i64)
    (body
      (let ctx (new Ctx (new Counter n0) 1))
      (do (call bump (get ctx ctr) 1))
      (assert (eq (get (get ctx ctr) n) n0))
      (ret (get (get ctx ctr) n)))))";
    let stale_mod = parse_module(stale_call_src).expect("parse stale_mod");
    let stale_rep = prove_module(&stale_mod, &Z3Config::default()).expect("prove stale_mod");
    assert!(
        !stale_rep.all_proved,
        "stale assertion after mut field call must fail"
    );

    // Negative 2: loop havoc on mut field call MUST invalidate un-preserved field assumptions.
    let stale_loop_src = "
(module ctx_mut_field_loop_havoc
  (struct Counter (field n i64))
  (struct Ctx (field ctr Counter))
  (fn bump
    (params (mut c Counter))
    (eff)
    (req (and (ge (get c n) 0) (le (get c n) 1000)))
    (ens (eq (get c n) (add (old (get c n)) 1)))
    (ret unit)
    (body (set_field c n (add (get c n) 1)) (ret unit)))
  (fn bad_loop_stale
    (params (val k i64))
    (eff alloc)
    (req (and (ge k 0) (le k 5)))
    (ret i64)
    (body
      (let ctx (new Ctx (new Counter 0)))
      (let_mut i 0)
      (while
        (inv (and (ge i 0) (le i k) (ge (get (get ctx ctr) n) 0) (le (get (get ctx ctr) n) 100)))
        (decreases (sub k i))
        (lt i k)
        (do (call bump (get ctx ctr)))
        (set i (add i 1)))
      (assert (eq (get (get ctx ctr) n) 0))
      (ret (get (get ctx ctr) n)))))";
    let loop_mod = parse_module(stale_loop_src).expect("parse loop_mod");
    let loop_rep = prove_module(&loop_mod, &Z3Config::default()).expect("prove loop_mod");
    assert!(
        !loop_rep.all_proved,
        "stale field assertion after loop mutating struct field must fail\nVCS:\n{}",
        terrane::wasm::generate_vcs_for_source(stale_loop_src).map_or_default(|o| o.smt_bundle)
    );
}

#[test]
fn switch_proves_dense_sparse_const_keys_loop_break_and_executes_br_table() {
    let ok_src = "
(module switch_e2e_ok
  (const TAG_HI i64 3)
  (fn dense_dispatch
    (params (val k i64))
    (eff)
    (ens (and (ge result 10) (le result 99)))
    (ret i64)
    (body
      (let_mut out 99)
      (switch k
        (case -1 (set out 10))
        (case 0 (set out 20))
        (case TAG_HI (set out 40))
        (default (set out 99)))
      (ret out)))

  (fn sparse_and_fallthrough
    (params (val k i64))
    (eff)
    (ens (and (ge result 0) (le result 1000)))
    (ret i64)
    (body
      (let_mut acc 5)
      (switch k
        (case -500 (set acc 100))
        (case 500 (set acc 200)))
      (ret acc)))

  (fn loop_switch_break
    (params (val n i64))
    (eff)
    (req (and (ge n 0) (le n 10)))
    (ens (and (ge result 0) (le result 200)))
    (ret i64)
    (body
      (let_mut i 0)
      (let_mut acc 0)
      (while
        (inv (and (ge i 0) (le i n) (ge acc 0) (le acc (mul i 20))))
        (decreases (sub n i))
        (lt i n)
        (switch i
          (case 0 (set acc (add acc 5)))
          (case 1 (set acc (add acc 15)))
          (case 2 (set acc (add acc 10)) (set i (add i 1)) (break))
          (default (set acc (add acc 1))))
        (set i (add i 1)))
      (ret acc))))";
    let ok_mod = parse_module(ok_src).expect("parse switch_e2e_ok");
    let rep = prove_module(&ok_mod, &Z3Config::default()).expect("prove switch_e2e_ok");
    assert!(rep.all_proved, "switch_e2e_ok must prove cleanly: {rep:#?}");

    // Emit Wasm (confirming `br_table` opcode 0x0E) and verify exact runtime behavior on all cases!
    let wasm = terrane::wasm::emit_wasm(&ok_mod).expect("emit switch wasm");
    assert!(
        wasm.windows(3).any(|w| w == [0xA7, 0x0E, 0x05]),
        "dense switch [-1..3] (tbl_len=5) must emit i32.wrap_i64 + br_table"
    );
    let cfg = terrane::wasm::RunConfig::default();
    for (arg, expect) in [
        (-2, "99"),
        (-1, "10"),
        (0, "20"),
        (1, "99"),
        (2, "99"),
        (3, "40"),
        (4, "99"),
    ] {
        let r = terrane::wasm::run_wasm(&wasm, "dense_dispatch", &[arg], &cfg).expect("run dense");
        assert_eq!(r.return_value.as_deref(), Some(expect), "dense({arg})");
    }
    for (arg, expect) in [(-500, "100"), (0, "5"), (500, "200")] {
        let r = terrane::wasm::run_wasm(&wasm, "sparse_and_fallthrough", &[arg], &cfg)
            .expect("run sparse");
        assert_eq!(r.return_value.as_deref(), Some(expect), "sparse({arg})");
    }
    for (arg, expect) in [(0, "0"), (1, "5"), (2, "20"), (5, "30")] {
        let r =
            terrane::wasm::run_wasm(&wasm, "loop_switch_break", &[arg], &cfg).expect("run loop");
        assert_eq!(r.return_value.as_deref(), Some(expect), "loop({arg})");
    }
}

#[test]
fn switch_rejects_bogus_postcondition_and_loop_havoc() {
    let bad_src = "
(module switch_e2e_bad
  (fn bad_post
    (params (val k i64))
    (eff)
    (ens (eq result 10))
    (ret i64)
    (body
      (let_mut out 0)
      (switch k
        (case 1 (set out 10))
        (default (set out 20)))
      (ret out)))
  (fn bad_loop_havoc
    (params (val n i64))
    (eff)
    (req (and (ge n 0) (le n 5)))
    (ret i64)
    (body
      (let_mut x 0)
      (let_mut i 0)
      (while
        (inv (and (ge i 0) (le i n)))
        (decreases (sub n i))
        (lt i n)
        (switch i
          (case 0 (set x 1))
          (default (set x 2)))
        (set i (add i 1)))
      (assert (eq x 0))
      (ret x))))";
    let bad_mod = parse_module(bad_src).expect("parse switch_e2e_bad");
    let bad_rep = prove_module(&bad_mod, &Z3Config::default()).expect("prove switch_e2e_bad");
    assert!(
        !bad_rep.all_proved && bad_rep.failed >= 2,
        "both bogus switch assertions must fail: {bad_rep:#?}"
    );
}

#[test]
fn switch_and_match_preserve_mut_struct_postconditions_and_exit_disjunctions() {
    let ok_src = "
(module switch_match_struct_ok
  (struct Buf (field data bytes) (field count i64))
  (enum Kind (variant One) (variant Two) (variant Three))
  (fn mk
    (params)
    (eff alloc)
    (ens (and (ge (get result count) 0) (le (get result count) (len (get result data)))))
    (ret Buf)
    (body (ret (new Buf (alloc_bytes 8) 0))))
  (fn touch
    (params (mut b Buf))
    (eff alloc)
    (req (and (ge (get b count) 0) (le (get b count) (len (get b data)))))
    (ens (and (ge (get b count) 0) (le (get b count) (len (get b data)))))
    (ret i64)
    (body (ret (get b count))))
  (fn finish
    (params (ref b Buf))
    (eff)
    (req (and (ge (get b count) 0) (le (get b count) (len (get b data)))))
    (ens (ge result 0))
    (ret i64)
    (body (ret (get b count))))
  (fn sw_with_default
    (params (val tag i64))
    (eff alloc)
    (ens (ge result 0))
    (ret i64)
    (body
      (let b (call mk))
      (switch tag
        (case 1 (do (call touch b)))
        (case 2 (do (call touch b)) (do (call touch b)))
        (default (do (call touch b))))
      (ret (call finish b))))
  (fn sw_no_default
    (params (val tag i64))
    (eff alloc)
    (ens (ge result 0))
    (ret i64)
    (body
      (let b (call mk))
      (switch tag
        (case 1 (do (call touch b)))
        (case 2 (do (call touch b))))
      (ret (call finish b))))
  (fn sw_early_default
    (params (val tag i64))
    (eff alloc)
    (ens (ge result 0))
    (ret i64)
    (body
      (let b (call mk))
      (switch tag
        (case 1 (do (call touch b)))
        (case 2 (do (call touch b)))
        (case 3 (do (call touch b)))
        (default (ret 0)))
      (assert (or (eq tag 1) (eq tag 2) (eq tag 3)))
      (ret (call finish b))))
  (fn sw_single_live
    (params (val tag i64))
    (eff alloc)
    (ens (ge result 0))
    (ret i64)
    (body
      (let b (call mk))
      (switch tag
        (case 1 (do (call touch b)))
        (default (ret 0)))
      (ret (call finish b))))
  (fn match_early_exit
    (params (val k Kind))
    (eff alloc)
    (ens (ge result 0))
    (ret i64)
    (body
      (let b (call mk))
      (match k
        (case One (do (call touch b)))
        (case Two (do (call touch b)))
        (case _ (ret 0)))
      (ret (call finish b)))))";
    let ok_mod = parse_module(ok_src).expect("parse switch_match_struct_ok");
    let ok_rep = prove_module(&ok_mod, &Z3Config::default()).expect("prove switch_match_struct_ok");
    assert!(
        ok_rep.all_proved,
        "mut struct postconditions must survive switch/match joins: {ok_rep:#?}"
    );
}
