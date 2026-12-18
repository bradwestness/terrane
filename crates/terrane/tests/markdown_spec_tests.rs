//! Tests for the VerifiedMark (`.trn.v.md`) dialect and chained comparisons.

use terrane::spec::{VerifyConfig, parse_spec, verify_module_against_spec};
use terrane::wasm::{export_wit_self_hosted, parse_module};

#[test]
fn markdown_spec_verifies_chained_comparisons_tables_fuzz_and_wit() {
    let md = r"
# bounded_math

Explanatory prose paragraphs are ignored by the verifier.

## Permissions
- Only: pure

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 500

## Behavior

### `clamp(x: int, lo: int, hi: int) -> int`
- Given `lo <= hi`
- Returns `lo <= result <= hi`

| x | lo | hi | returns |
| --- | --- | --- | --- |
| -5 | 0 | 10 | 0 |
| 5 | 0 | 10 | 5 |
| 25 | 0 | 10 | 10 |

#### Fuzz (30 runs, `v`: int(-50..=50))
- `clamp(v, 0, 10) == if v < 0 { 0 } else { if v > 10 { 10 } else { v } }`
";
    let trn = "(module bounded_math
      (fn clamp
        (params (val x i64) (val lo i64) (val hi i64))
        (eff)
        (ret i64)
        (body
          (if (lt x lo)
            (then (ret lo))
            (else
              (if (gt x hi)
                (then (ret hi))
                (else (ret x))))))))";

    let spec = parse_spec(md).expect("auto-detect and parse markdown spec");
    let module = parse_module(trn).expect("parse module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());

    assert!(
        report.passed,
        "expected pass, failures: {:?}",
        report.failures
    );
    assert_eq!(report.obligations_proved, 3);
    assert_eq!(report.scenarios_passed, 33); // 3 table rows + 30 property runs

    let wit = export_wit_self_hosted(md).expect("export wit");
    assert!(wit.contains("export clamp: func(x: s64, lo: s64, hi: s64) -> s64;"));
}

#[test]
fn markdown_spec_enforces_only_permissions_and_anti_cheat_result_param() {
    let md_bad_param = r"
# bad
## Behavior
### `f(result: int) -> int`
- Returns `>= 0`
";
    let err = parse_spec(md_bad_param).expect_err("must reject reserved 'result' param");
    assert!(err.message.contains("reserved"));

    let md_pure = r"
# pure_only
## Permissions
- Only: pure
## Behavior
### `f(x: int) -> int`
- Returns `== x`
";
    let sneaky_io = "(module pure_only
      (fn f
        (params (val x i64))
        (eff io)
        (ret i64)
        (body
          (do (host io.write_i64 x))
          (ret x))))";

    let spec = parse_spec(md_pure).expect("parse pure md");
    let module = parse_module(sneaky_io).expect("parse sneaky module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(!report.passed);
    assert!(report.failures.iter().any(|f| f.stage == "capabilities"));
}

#[test]
fn markdown_spec_rejects_duplicate_sections_and_bad_table_columns() {
    let dup = r"
# dup
## Permissions
- Only: pure
## Permissions
- Only: `alloc`
";
    assert!(parse_spec(dup).is_err());

    let bad_table = r"
# bad_table
## Behavior
### `inc(x: int) -> int`
| wrong_col | returns |
| --- | --- |
| 1 | 2 |
";
    assert!(parse_spec(bad_table).is_err());
}

#[test]
fn markdown_spec_handles_colon_directives_and_rejects_typos_and_unclosed_fences() {
    // Colon syntax (`Given:` / `Returns:`) must be parsed, never silently dropped.
    let with_colons = r"
# colon_ok
## Behavior
### `id(x: int) -> int`
- Given: `x >= 0`
- Returns: `>= 0`
";
    let parsed = parse_spec(with_colons).expect("colon directives should parse");
    assert_eq!(parsed.exports[0].requires.len(), 1);
    assert_eq!(parsed.exports[0].ensures.len(), 1);

    // Typo or retired keyword in a contract bullet must error instead of being silently ignored.
    let typo_bullet = r"
# typo
## Behavior
### `id(x: int) -> int`
- Return `>= 0`
";
    assert!(parse_spec(typo_bullet).is_err());

    // Unclosed code fence must error instead of silently swallowing the rest of the spec.
    let unclosed_fence = r"
# fenced
```
## Permissions
- Only: pure
";
    assert!(parse_spec(unclosed_fence).is_err());

    // Combining `Only:` with `Allow:` or `Only:` twice must error.
    let conflicting_only = r"
# conflict
## Permissions
- Only: `alloc`
- Allow: `io`
";
    assert!(parse_spec(conflicting_only).is_err());

    // Property rule calling wrong function name or stray bullet after table must error.
    let wrong_prop_callee = r"
# prop_mismatch
## Behavior
### `inc(x: int) -> int`
#### Fuzz (5 runs, `x`: int(0..=10))
- `other(x) == x + 1`
";
    assert!(parse_spec(wrong_prop_callee).is_err());

    let bullet_after_table = r"
# bad_table_bullet
## Behavior
### `inc(x: int) -> int`
| x | returns |
| --- | --- |
| 1 | 2 |
- `inc(1) == 2`
";
    assert!(parse_spec(bullet_after_table).is_err());
}

#[test]
fn markdown_spec_verifies_rich_typed_tables_structs_enums_bufs_bytes_seed_stdout() {
    let md = r#"
# rich_demo

## Permissions
- Only: `alloc, io, rng`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 16 KB
- Fuel: <= 10,000

## Behavior

### `shift_pt(p: Point, dx: int, dy: int) -> Point`
| p | dx | dy | returns |
| --- | --- | --- | --- |
| Point { x: 1, y: 2 } | 3 | 4 | Point { x: 4, y: 6 } |
| { y: 10, x: -5 } | 5 | -10 | { x: 0, y: 0 } |

### `sum_buf(xs: buf) -> int`
| xs | returns |
| --- | --- |
| [] | 0 |
| [10, 20, 0x0A] | 40 |

### `classify(n: int) -> Outcome`
| n | returns |
| --- | --- |
| 0 | Empty |
| 7 | Value(7) |

### `emit_tag(prefix: bytes) -> int`
| seed | prefix | returns | stdout |
| --- | --- | --- | --- |
| 42 | "a|b:" | 4 | "a|b:" |
"#;

    let trn = r"(module rich_demo
      (struct Point (field x i64) (field y i64))
      (enum Outcome (variant Empty) (variant Value i64))

      (fn shift_pt
        (params (ref p Point) (val dx i64) (val dy i64))
        (eff alloc)
        (ret Point)
        (body (ret (new Point (add (get p x) dx) (add (get p y) dy)))))

      (fn sum_buf
        (params (ref xs buf))
        (eff)
        (ret i64)
        (body
          (let n (len xs))
          (let_mut i 0)
          (let_mut acc 0)
          (while
            (inv (and (ge i 0) (le i n)))
            (lt i n)
            (set acc (add acc (load xs i)))
            (set i (add i 1)))
          (ret acc)))

      (fn classify
        (params (val n i64))
        (eff alloc)
        (ret Outcome)
        (body
          (if (eq n 0)
            (then (ret (make Outcome Empty)))
            (else (ret (make Outcome Value n))))))

      (fn emit_tag
        (params (ref prefix bytes))
        (eff io rng)
        (ret i64)
        (body
          (let _r (host rng.next_i64))
          (do (host io.write_bytes prefix))
          (ret (len prefix)))))";

    let spec = parse_spec(md).expect("parse rich markdown spec");
    let module = parse_module(trn).expect("parse rich module");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(report.passed, "expected rich spec to pass: {report:#?}");
    assert_eq!(report.scenarios_passed, 7);

    // Wrong stdout or wrong enum payload must fail cleanly with a scenario diagnostic.
    let bad_stdout_md = md.replace(
        "| 42 | \"a|b:\" | 4 | \"a|b:\" |",
        "| 42 | \"a|b:\" | 4 | \"nope\" |",
    );
    let bad_spec = parse_spec(&bad_stdout_md).expect("parse bad stdout spec");
    let bad_rep = verify_module_against_spec(&bad_spec, &module, &VerifyConfig::default());
    assert!(!bad_rep.passed);
    assert!(
        bad_rep
            .failures
            .iter()
            .any(|f| f.stage == "scenario" && f.message.contains("stdout")),
        "expected stdout mismatch failure, got: {bad_rep:#?}"
    );
}

#[test]
fn markdown_spec_supports_constants_multiline_cases_and_safe_file_fixtures() {
    let tmp =
        std::env::temp_dir().join(format!("terrane_spec_fixture_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).expect("mkdir tmp");
    std::fs::write(tmp.join("sample.txt"), b"one two\nthree four\n").expect("write fixture");

    let md = r#"
# const_case_demo

## Permissions
- Only: `alloc`

## Constants
- `MAX_N = 10`
- `BASE_WORD`: `"hello"`
- `KV_PAIR`: `"a=b"`

## Limits
- Wasm size: <= 4 KB
- Memory: <= 16 KB
- Fuel: <= 10,000

## Behavior

### `double_clamped(n: int) -> int`
- Given `0 <= n <= MAX_N`
- Returns `0 <= result <= 20`

| n | returns |
| --- | --- |
| MAX_N | 20 |

#### Fuzz (5 runs, `n`: int(0..=MAX_N))
- `double_clamped(n) == n * 2`

### `byte_len(src: bytes) -> int`
- Returns `result == len(src)`

| src | returns |
| --- | --- |
| BASE_WORD | 5 |
| KV_PAIR | 3 |
| @file("sample.txt") | 19 |

#### Case: multiline fenced input
- `src`:
```text
line 1
line 2
```
- `returns`: `13`
"#;

    let trn = r"(module const_case_demo
      (fn double_clamped
        (params (val n i64))
        (eff)
        (req (and (ge n 0) (le n 10)))
        (ens (and (ge result 0) (le result 20)))
        (ret i64)
        (body (ret (mul n 2))))
      (fn byte_len
        (params (ref src bytes))
        (eff)
        (ens (eq result (len src)))
        (ret i64)
        (body (ret (len src)))))";

    let spec = parse_spec(md).expect("parse const/case spec");
    let module = parse_module(trn).expect("parse module");
    let cfg = VerifyConfig {
        plate_search_roots: vec![tmp.clone()],
        ..VerifyConfig::default()
    };
    let report = verify_module_against_spec(&spec, &module, &cfg);
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(
        report.passed,
        "expected constants/case/fixture spec to pass: {report:#?}"
    );
    assert!(report.scenarios_passed >= 6);
}

#[test]
fn markdown_spec_rejects_unsafe_file_fixtures() {
    let trn = r"(module bad_file
      (fn byte_len
        (params (ref src bytes))
        (eff)
        (ens (eq result (len src)))
        (ret i64)
        (body (ret (len src)))))";
    let module = parse_module(trn).expect("parse module");

    // Path traversal and absolute paths in @file(...) must be rejected at parse time.
    let bad_traversal = r#"
# bad_file
## Behavior
### `byte_len(src: bytes) -> int`
| src | returns |
| --- | --- |
| @file("../secret.txt") | 0 |
"#;
    assert!(parse_spec(bad_traversal).is_err());

    let bad_abs = r#"
# bad_abs
## Behavior
### `byte_len(src: bytes) -> int`
| src | returns |
| --- | --- |
| @file("/etc/passwd") | 0 |
"#;
    assert!(parse_spec(bad_abs).is_err());

    #[cfg(unix)]
    {
        let outer = std::env::temp_dir().join(format!("terrane_spec_outer_{}", std::process::id()));
        let inner = std::env::temp_dir().join(format!("terrane_spec_inner_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&outer);
        let _ = std::fs::remove_dir_all(&inner);
        std::fs::create_dir_all(&outer).expect("mkdir outer");
        std::fs::create_dir_all(&inner).expect("mkdir inner");
        std::fs::write(outer.join("secret.txt"), b"topsecret").expect("write secret");
        std::os::unix::fs::symlink(outer.join("secret.txt"), inner.join("escape.txt"))
            .expect("create symlink");

        let sym_md = r#"
# sym_escape
## Behavior
### `byte_len(src: bytes) -> int`
| src | returns |
| --- | --- |
| @file("escape.txt") | 9 |
"#;
        let sym_spec = parse_spec(sym_md).expect("parse symlink spec");
        let sym_cfg = VerifyConfig {
            plate_search_roots: vec![inner.clone()],
            ..VerifyConfig::default()
        };
        let sym_rep = verify_module_against_spec(&sym_spec, &module, &sym_cfg);
        let _ = std::fs::remove_dir_all(&outer);
        let _ = std::fs::remove_dir_all(&inner);
        assert!(!sym_rep.passed, "expected symlink escape to be rejected");
        assert!(
            sym_rep
                .failures
                .iter()
                .any(|f| f.stage == "scenario" && f.message.contains("fixture load failed")),
            "expected confined-fs fixture load rejection, got: {sym_rep:#?}"
        );
    }
}

#[test]
fn markdown_spec_verifies_mermaid_state_diagram_exhaustively_across_return_modes() {
    let md = r"
# door_fsm

## Permissions
- Only: `alloc`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 4 KB
- Fuel: <= 10,000

## Behavior

### `is_done(state: DoorState) -> bool`

### `step_door(state: DoorState, ev: DoorEvent) -> DoorStep`

#### State Machine
- Terminal check: `is_done`

```mermaid
stateDiagram-v2
    direction LR
    %% Normal lifecycle
    [*] --> Closed
    Closed --> Open : Unlock
    Open --> Closed : Lock
    Closed --> Sealed : Seal
    Open --> Sealed : Seal
    Sealed --> [*]
```

### `step_direct(state: DoorState, ev: DoorEvent) -> DoorState`

#### State Machine
```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open : Unlock
    Open --> Closed : Lock
    Closed --> Sealed : Seal
    Open --> Sealed : Seal
    Sealed --> [*]
```
";

    let trn = r"(module door_fsm
      (enum DoorState (variant Closed) (variant Open) (variant Sealed))
      (enum DoorEvent (variant Unlock) (variant Lock) (variant Seal))
      (enum DoorStep (variant Moved DoorState) (variant Denied i64))

      (fn is_done
        (params (val state DoorState))
        (eff)
        (ret bool)
        (body
          (match state
            (case (Sealed) (ret true))
            (case _ (ret false)))))

      (fn step_door
        (params (val state DoorState) (val ev DoorEvent))
        (eff alloc)
        (ret DoorStep)
        (body
          (match state
            (case (Closed)
              (match ev
                (case (Unlock) (ret (make DoorStep Moved (make DoorState Open))))
                (case (Seal) (ret (make DoorStep Moved (make DoorState Sealed))))
                (case _ (ret (make DoorStep Denied 1)))))
            (case (Open)
              (match ev
                (case (Lock) (ret (make DoorStep Moved (make DoorState Closed))))
                (case (Seal) (ret (make DoorStep Moved (make DoorState Sealed))))
                (case _ (ret (make DoorStep Denied 1)))))
            (case (Sealed) (ret (make DoorStep Denied 2))))))

      (fn step_direct
        (params (val state DoorState) (val ev DoorEvent))
        (eff)
        (ret DoorState)
        (body
          (match state
            (case (Closed)
              (match ev
                (case (Unlock) (ret (make DoorState Open)))
                (case (Seal) (ret (make DoorState Sealed)))
                (case _ (ret state))))
            (case (Open)
              (match ev
                (case (Lock) (ret (make DoorState Closed)))
                (case (Seal) (ret (make DoorState Sealed)))
                (case _ (ret state))))
            (case (Sealed) (ret state))))))";

    let spec = parse_spec(md).expect("parse mermaid fsm spec");
    let module = parse_module(trn).expect("parse door_fsm module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(rep.passed, "expected mermaid FSM spec to pass: {rep:#?}");
    // 9 (step_door 3x3) + 3 (is_done) + 9 (step_direct 3x3) = 21 exhaustive checks.
    assert_eq!(rep.scenarios_passed, 21);
}

#[test]
fn markdown_spec_mermaid_catches_backdoors_wrong_targets_and_bad_diagrams() {
    let md = r"
# door_fsm
## Permissions
- Only: `alloc`
## Behavior
### `is_done(state: DoorState) -> bool`
### `step_door(state: DoorState, ev: DoorEvent) -> DoorStep`
#### State Machine
- Terminal check: `is_done`
```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open : Unlock
    Open --> Closed : Lock
    Closed --> Sealed : Seal
    Sealed --> [*]
```
";
    // Buggy module: allows undocumented backdoor `Sealed --(Unlock)--> Open` AND breaks `is_done`.
    let buggy_trn = r"(module door_fsm
      (enum DoorState (variant Closed) (variant Open) (variant Sealed))
      (enum DoorEvent (variant Unlock) (variant Lock) (variant Seal))
      (enum DoorStep (variant Moved DoorState) (variant Denied i64))

      (fn is_done
        (params (val state DoorState))
        (eff)
        (ret bool)
        (body (ret false)))

      (fn step_door
        (params (val state DoorState) (val ev DoorEvent))
        (eff alloc)
        (ret DoorStep)
        (body
          (match state
            (case (Closed)
              (match ev
                (case (Unlock) (ret (make DoorStep Moved (make DoorState Open))))
                (case (Seal) (ret (make DoorStep Moved (make DoorState Sealed))))
                (case _ (ret (make DoorStep Denied 1)))))
            (case (Open)
              (match ev
                (case (Lock) (ret (make DoorStep Moved (make DoorState Closed))))
                (case _ (ret (make DoorStep Denied 1)))))
            (case (Sealed)
              (match ev
                (case (Unlock) (ret (make DoorStep Moved (make DoorState Open))))
                (case _ (ret (make DoorStep Denied 2)))))))))";

    let spec = parse_spec(md).expect("parse spec");
    let module = parse_module(buggy_trn).expect("parse buggy module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(!rep.passed, "expected backdoor + terminal bug to fail");
    assert!(
        rep.failures
            .iter()
            .any(|f| f.message.contains("forbidden transition (Sealed, Unlock)")),
        "expected closed-world backdoor failure, got: {rep:#?}"
    );
    assert!(
        rep.failures
            .iter()
            .any(|f| f.message.contains("terminal check is_done(Sealed)")),
        "expected terminal check failure, got: {rep:#?}"
    );

    // Parse-time hygiene: outgoing edge from terminal state and duplicate edges are rejected.
    let bad_terminal = "# t\n## Behavior\n### `f(s: S, e: E) -> S`\n#### State Machine\n```mermaid\nstateDiagram-v2\nDone --> [*]\nDone --> Open : Reset\n```\n";
    assert!(parse_spec(bad_terminal).is_err());

    let bad_dup = "# t\n## Behavior\n### `f(s: S, e: E) -> S`\n#### State Machine\n```mermaid\nstateDiagram-v2\nA --> B : Go\nA --> C : Go\n```\n";
    assert!(parse_spec(bad_dup).is_err());

    let bad_header = "# t\n## Behavior\n### `f(s: S, e: E) -> S`\n#### State Machine\n```mermaid\nflowchart LR\nA --> B\n```\n";
    assert!(parse_spec(bad_header).is_err());
}

#[test]
fn markdown_spec_simulate_runs_multi_seed_sweeps_and_reports_failing_seed() {
    let md = r"
# sim_demo

## Permissions
- Only: `rng`

## Constants
- `BOUND = 10`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 0 B
- Fuel: <= 1,000

## Behavior

### `draw_bounded(upper: int) -> int`
- Given `upper > 0`
- Returns `0 <= result < upper`

#### Simulate (25 seeds, seed_start: 500)
- `draw_bounded(BOUND) >= 0`
- `draw_bounded(BOUND) < BOUND`
- `draw_bounded(1) == 0`
- `draw_bounded(BOUND) != -1`
";
    let trn = r"(module sim_demo
      (fn draw_bounded
        (params (val upper i64))
        (eff rng)
        (req (gt upper 0))
        (ens (and (ge result 0) (lt result upper)))
        (ret i64)
        (body
          (let raw (host rng.next_i64))
          (let pos (band raw 9223372036854775807))
          (let r (rem pos upper))
          (if (lt r 0) (then (ret 0)))
          (if (ge r upper) (then (ret 0)))
          (ret r))))";

    let spec = parse_spec(md).expect("parse simulate spec");
    let module = parse_module(trn).expect("parse module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(rep.passed, "expected Simulate sweep to pass: {rep:#?}");
    assert_eq!(rep.scenarios_passed, 100);

    // Rare-seed failure must report `stage == "simulate"` and exact failing `seed` witness.
    let strict_md = md.replace(
        "- `draw_bounded(BOUND) < BOUND`",
        "- `draw_bounded(BOUND) < 5`",
    );
    let strict_spec = parse_spec(&strict_md).expect("parse strict spec");
    let strict_rep = verify_module_against_spec(&strict_spec, &module, &VerifyConfig::default());
    assert!(!strict_rep.passed, "expected rare-seed failure");
    let sim_fail = strict_rep
        .failures
        .iter()
        .find(|f| f.stage == "simulate")
        .expect("simulate failure");
    let seed_str = sim_fail
        .witness
        .as_ref()
        .and_then(|w| w.get("seed"))
        .expect("failing seed witness");
    let seed_num: u64 = seed_str.parse().expect("numeric seed");
    assert!((500..525).contains(&seed_num));

    // Parse-time hygiene checks.
    assert!(
        parse_spec(
            "# s\n## Behavior\n### `f(x: int) -> int`\n#### Simulate (0 seeds)\n- `f(1) == 1`\n"
        )
        .is_err()
    );
    assert!(
        parse_spec(
            "# s\n## Behavior\n### `f(x: int) -> int`\n#### Simulate (20000 seeds)\n- `f(1) == 1`\n"
        )
        .is_err()
    );
    assert!(
        parse_spec(
            "# s\n## Behavior\n### `f(x: int) -> int`\n#### Simulate (5 seeds)\n- `other(1) == 1`\n"
        )
        .is_err()
    );
}

#[test]
fn markdown_spec_verifies_mermaid_sequence_and_flowchart_topology() {
    let md = r#"
# seq_demo

## Permissions
- Only: `alloc, io`

## Constants
- `MSG = "hi\n"`

## Limits
- Wasm size: <= 2 KB
- Memory: <= 4 KB
- Fuel: <= 10,000

## Behavior

### `double(x: int) -> int`

### `say_hi() -> unit`

## Sequence: call and stdout trace
```mermaid
sequenceDiagram
    participant Caller
    participant Svc
    Caller->>Svc: double(21)
    Svc-->>Caller: 42
    Caller->>Svc: say_hi()
    Svc-->>Caller: unit
    Note right of Svc: stdout MSG
```
"#;
    let trn = r#"(module seq_demo
      (fn double
        (params (val x i64))
        (eff)
        (ret i64)
        (body (ret (mul x 2))))
      (fn say_hi
        (params)
        (eff io)
        (ret unit)
        (body
          (do (host io.write_bytes "hi\n"))
          (ret unit))))"#;

    let spec = parse_spec(md).expect("parse sequence spec");
    let module = parse_module(trn).expect("parse module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(rep.passed, "expected sequence spec to pass: {rep:#?}");
    assert_eq!(rep.scenarios_passed, 2);

    // Wrong sequence response must fail cleanly.
    let bad_seq = md.replace("Svc-->>Caller: 42", "Svc-->>Caller: 99");
    let bad_rep = verify_module_against_spec(
        &parse_spec(&bad_seq).expect("parse"),
        &module,
        &VerifyConfig::default(),
    );
    assert!(!bad_rep.passed);
    assert!(
        bad_rep
            .failures
            .iter()
            .any(|f| f.message.contains("returned 42, expected 99"))
    );

    // Closed-world flowchart topology catches missing deps, capability mismatch, and cycles.
    let bad_topo_md = r"
# topo_demo
## Permissions
- Only: `alloc`
## Topology
```mermaid
flowchart LR
    topo_demo -->|io| hidden_plate
    hidden_plate --> topo_demo
```
## Behavior
### `double(x: int) -> int`
";
    let topo_rep = verify_module_against_spec(
        &parse_spec(bad_topo_md).expect("parse bad topo"),
        &module,
        &VerifyConfig::default(),
    );
    assert!(!topo_rep.passed);
    assert!(
        topo_rep
            .failures
            .iter()
            .any(|f| f.stage == "topology" && f.message.contains("forbidden by spec permissions")),
        "expected forbidden capability error, got: {topo_rep:#?}"
    );
    assert!(
        topo_rep
            .failures
            .iter()
            .any(|f| f.stage == "topology" && f.message.contains("undeclared dependency")),
        "expected undeclared dependency error, got: {topo_rep:#?}"
    );
    assert!(
        topo_rep
            .failures
            .iter()
            .any(|f| f.stage == "topology" && f.message.contains("cyclic dependency")),
        "expected cycle error, got: {topo_rep:#?}"
    );

    // Parse-time hygiene: unanswered sequence call must be rejected.
    let unanswered = "# s\n## Behavior\n### `f() -> int`\n## Sequence\n```mermaid\nsequenceDiagram\nA->>B: f()\n```\n";
    assert!(parse_spec(unanswered).is_err());
}

#[test]
fn markdown_spec_hierarchical_functions_docstrings_and_wit_comments() {
    let md = r"
# math/clamp_demo

Deterministic clamping utilities with rich documentation.
Designed for Rustdoc-style API generation.

## Permissions
- Only: `pure`

## Limits
- Wasm size: <= 1 KB
- Memory: 0 B
- Fuel: <= 1,000

## Behavior

### `clamp(x: int, lo: int, hi: int) -> int`

Clamps `x` into the closed interval `[lo, hi]`.

- Param `x`: Candidate integer value to clamp.
- Param `lo`: Inclusive lower bound.
- Param `hi`: Inclusive upper bound (must be `>= lo`).

- Given `lo <= hi`
- Returns `>= lo`
- Returns `<= hi`

| x | lo | hi | returns |
| - | -- | -- | ------- |
| -5 | 0 | 10 | 0 |
| 4 | 0 | 10 | 4 |
| 99 | 0 | 10 | 10 |

#### Fuzz (10 runs, `x`: int(-50..=50))
- `clamp(x, 0, 10) == clamp(x, 0, 10)`
";

    let spec = parse_spec(md).expect("parse hierarchical spec");
    assert_eq!(
        spec.doc.as_deref(),
        Some(
            "Deterministic clamping utilities with rich documentation. Designed for Rustdoc-style API generation."
        )
    );
    assert_eq!(spec.exports.len(), 1);
    let exp = &spec.exports[0];
    assert_eq!(exp.name, "clamp");
    assert_eq!(
        exp.doc.as_deref(),
        Some("Clamps `x` into the closed interval `[lo, hi]`.")
    );
    assert_eq!(
        exp.params[0].doc.as_deref(),
        Some("Candidate integer value to clamp.")
    );
    assert_eq!(exp.params[1].doc.as_deref(), Some("Inclusive lower bound."));
    assert_eq!(
        exp.params[2].doc.as_deref(),
        Some("Inclusive upper bound (must be `>= lo`).")
    );
    assert_eq!(exp.requires.len(), 1);
    assert_eq!(exp.ensures.len(), 2);
    assert_eq!(spec.scenario_count, 4);

    let wit = export_wit_self_hosted(md).expect("export wit");
    assert!(wit.contains("/// Deterministic clamping utilities with rich documentation."));
    assert!(wit.contains("/// Clamps `x` into the closed interval `[lo, hi]`."));

    // Validation: unknown `- Param` name must be rejected.
    let bad_param = "# s\n## Behavior\n### `f(x: int) -> int`\n- Param `bogus`: oops\n";
    assert!(parse_spec(bad_param).is_err());

    // Validation: subsection heading directly under `## Behavior` (before any `### fn`) must fail.
    let misplaced = "# s\n## Behavior\n### Examples\n";
    assert!(parse_spec(misplaced).is_err());
}

fn assert_doc_footer_and_links(html: &str, version_badge: &str) {
    assert!(html.contains("class=\"doc-footer\""));
    assert!(html.contains(version_badge));
    assert!(html.contains("https://terrane.westness.cc/"));
    assert!(html.contains("https://github.com/bradwestness/terrane/wiki"));
    assert!(html.contains("id=\"theme-toggle\""));
    assert!(html.contains("data-theme"));
}

#[test]
fn docgen_generates_searchable_api_docs_from_specs_dir() {
    let specs_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .parent()
        .expect("repo root")
        .join("plates");
    let out_dir = std::env::temp_dir().join(format!(
        "terrane-docgen-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));

    let rep = terrane::spec::generate_api_docs(&specs_dir, &out_dir).expect("generate api docs");
    assert!(rep.modules_documented >= 30);
    assert!(rep.plates_indexed >= 5);
    assert!(rep.functions_documented >= 80);

    let version_badge = format!("v{}", env!("CARGO_PKG_VERSION"));
    let index = std::fs::read_to_string(out_dir.join("index.html")).expect("read index.html");
    assert!(index.contains("Terrane API Reference"));
    assert!(index.contains("arena_sum"));
    assert!(index.contains("compiler/orchestrator"));
    assert!(index.contains("<svg"));
    assert_doc_footer_and_links(&index, &version_badge);

    let css = std::fs::read_to_string(out_dir.join("style.css")).expect("read style.css");
    assert!(css.contains(".fn-card") && css.contains(".doc-footer") && css.contains(".site-link"));

    let arena_html = std::fs::read_to_string(out_dir.join("modules").join("arena_sum.html"))
        .expect("read arena_sum.html");
    assert!(arena_html.contains("fill_and_sum"));
    assert!(arena_html.contains("Z3 Contracts"));
    assert!(arena_html.contains("Examples"));
    assert!(arena_html.contains("Property Fuzzing"));
    assert_doc_footer_and_links(&arena_html, &version_badge);

    // Verify Mermaid FSM, Topology, Dependencies, and Chaos Simulation sections render via doc_emit.wasm.
    let fsm_html =
        std::fs::read_to_string(out_dir.join("modules").join("examples__order_fsm.html"))
            .expect("read examples__order_fsm.html");
    assert!(fsm_html.contains("State Machine"));
    assert!(fsm_html.contains("stateDiagram-v2"));
    let sim_html =
        std::fs::read_to_string(out_dir.join("modules").join("examples__telemetry_sim.html"))
            .expect("read examples__telemetry_sim.html");
    assert!(sim_html.contains("Dependencies"));
    let retry_html =
        std::fs::read_to_string(out_dir.join("modules").join("examples__retry_broker.html"))
            .expect("read examples__retry_broker.html");
    assert!(retry_html.contains("Chaos Simulation"));

    // Verify HTML escaping on untrusted docstrings prevents XSS.
    let xss_dir = out_dir.join("xss_specs");
    let xss_out = out_dir.join("xss_out");
    std::fs::create_dir_all(&xss_dir).expect("mkdir xss");
    std::fs::write(
        xss_dir.join("xss_demo.trn.v.md"),
        "# xss_demo\n\nModule <script>alert(1)</script> doc.\n\n## Permissions\n- Only: pure\n\n## Behavior\n\n### `id(x: int) -> int`\n\nFn <img src=x onerror=alert(2)> doc.\n\n- Param `x`: Param <b>bold</b>.\n",
    )
    .expect("write xss spec");
    terrane::spec::generate_api_docs(&xss_dir, &xss_out).expect("generate xss docs");
    let xss_mod = std::fs::read_to_string(xss_out.join("modules").join("xss_demo.html"))
        .expect("read xss_demo.html");
    assert!(!xss_mod.contains("<script>alert(1)</script>"));
    assert!(!xss_mod.contains("<img src=x"));
    assert!(xss_mod.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(xss_mod.contains("&lt;img src=x onerror=alert(2)&gt;"));
    assert!(xss_mod.contains("&lt;b&gt;bold&lt;/b&gt;"));
    assert!(xss_mod.contains("securityLevel:'strict'"));

    // Slug collisions must be rejected cleanly by self-hosted `cli/doc/generator`.
    let dup_dir = out_dir.join("dup_specs");
    let dup_out = out_dir.join("dup_out");
    std::fs::create_dir_all(&dup_dir).expect("mkdir dup");
    std::fs::write(dup_dir.join("a.trn.v.md"), "# a/b\n\n## Behavior\n").expect("write a");
    std::fs::write(dup_dir.join("b.trn.v.md"), "# a__b\n\n## Behavior\n").expect("write b");
    let dup_err = terrane::spec::generate_api_docs(&dup_dir, &dup_out)
        .expect_err("expected slug collision error");
    assert!(
        dup_err.contains("slug collision"),
        "unexpected slug collision error: {dup_err}"
    );

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn docgen_supports_custom_logo_theme_toggle_scrollbars_and_terrane_terminology() {
    let repo_root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .parent()
        .expect("repo root")
        .to_path_buf();
    let specs_dir = repo_root.join("plates").join("greeter");
    let logo_src = repo_root.join("assets").join("icon.png");
    let out_dir = std::env::temp_dir().join(format!(
        "terrane-docgen-logo-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_nanos()
    ));

    terrane::spec::generate_api_docs_with_logo(&specs_dir, &out_dir, Some(&logo_src))
        .expect("generate api docs with logo");

    // Logo copied to `<out_dir>/logo.png` and wired into both index and Terrane pages.
    let copied_logo = out_dir.join("logo.png");
    assert!(copied_logo.is_file());
    assert_eq!(
        std::fs::read(&copied_logo).expect("read copied logo"),
        std::fs::read(&logo_src).expect("read source logo")
    );

    let index = std::fs::read_to_string(out_dir.join("index.html")).expect("read index.html");
    assert!(index.contains("<link rel=\"icon\" href=\"logo.png\">"));
    assert!(index.contains("class=\"brand-logo\" src=\"logo.png\""));
    assert!(index.contains("Terranes,") && index.contains("Filter terranes &amp; functions"));
    assert!(index.contains("<div class=\"side-h\">Terranes</div>"));

    let main_html = std::fs::read_to_string(out_dir.join("modules").join("greeter__main.html"))
        .expect("read greeter__main.html");
    assert!(main_html.contains("<link rel=\"icon\" href=\"../logo.png\">"));
    assert!(main_html.contains("class=\"brand-logo\" src=\"../logo.png\""));
    assert!(main_html.contains("<div class=\"side-h\">All Terranes</div>"));

    let css = std::fs::read_to_string(out_dir.join("style.css")).expect("read style.css");
    assert!(css.contains("[data-theme=\"light\"]"));
    assert!(css.contains("prefers-color-scheme:light"));
    assert!(css.contains("scrollbar-width:thin"));
    assert!(css.contains("::-webkit-scrollbar-thumb"));

    // Missing logo file fails cleanly.
    let missing_err = terrane::spec::generate_api_docs_with_logo(
        &specs_dir,
        &out_dir,
        Some(&out_dir.join("does-not-exist.png")),
    )
    .expect_err("expected missing logo error");
    assert!(missing_err.contains("failed to read logo"));

    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn self_hosted_inline_expr_lowering_handles_edge_cases_and_long_chains() {
    for (expr, expected) in [
        ("-0", "0"),
        ("0_0", "0"),
        ("--5", "5"),
        ("-(x)", "(neg x)"),
        ("1_", "1"),
        ("f()", "(call f)"),
        ("f(a,)", "(call f a)"),
        ("f(x).a.b", "(get (get (call f x) a) b)"),
        ("(a).b", "(get a b)"),
        ("add(1, 2)", "(call add 1 2)"),
        ("a.true", "(get a true)"),
        ("1 + 2 // trailing comment\n", "(add 1 2)"),
    ] {
        let out = lower_inline_expr(expr)
            .unwrap_or_else(|e| panic!("expected '{expr}' to lower cleanly, got error: {e}"));
        assert_eq!(out, expected, "mismatch for '{expr}'");
    }

    // 70-operator left-associative chains must parse & emit without hitting depth caps.
    let long_add = vec!["a"; 71].join(" + ");
    let lowered_add = lower_inline_expr(&long_add).expect("70-op + chain must lower");
    assert!(lowered_add.starts_with("(add "));

    let long_conj = vec!["c"; 71].join(" and ");
    let lowered_conj = lower_inline_expr(&long_conj).expect("70-op and chain must lower");
    assert!(lowered_conj.starts_with("(and "));

    // Invalid inputs must fail cleanly.
    for bad in [
        "",
        "   // comment only",
        "9223372036854775808",
        "x is 123",
        "x is true",
        "a.123",
        "(a + b",
        "if x { 1 } else { 2",
        "a b",
        "true()",
    ] {
        let res = lower_inline_expr(bad);
        assert!(
            res.is_err(),
            "expected '{bad}' to be rejected, got: {res:?}"
        );
    }
}

fn lower_inline_expr(input: &str) -> Result<String, String> {
    let bytes = terrane::wasm::run_wasm_args(
        terrane::wasm::BOOTSTRAP_ORCHESTRATOR_WASM,
        "lower_inline_expr",
        &[terrane::wasm::WasmArg::Bytes(input.as_bytes())],
        terrane::wasm::OutputKind::Bytes,
        &terrane::wasm::RunConfig {
            fuel_limit: 5_000_000,
            ..terrane::wasm::RunConfig::default()
        },
    )
    .expect("wasm run")
    .output_bytes
    .expect("bytes");
    if bytes.first() == Some(&0) {
        return Err(String::from_utf8_lossy(&bytes[1..]).into_owned());
    }
    Ok(String::from_utf8(bytes).expect("valid utf8"))
}

#[test]
fn fuzz_run_cap_and_sampler_errors_fail_verification_explicitly() {
    let over_cap = "# too_many_fuzz\n\n## Behavior\n\n### `id(x: int) -> int`\n\n#### Fuzz (100001 runs, `x`: int(0..=10))\n- `id(x) == x`\n";
    assert!(
        parse_spec(over_cap).is_err(),
        "Property run count > 100_000 must fail at parse time"
    );

    // Direct invalid generator range (`lo > hi`) must fail inside `cli.wasm::run_algebraic_property`.
    let module = parse_module(
        "(module bad_prop (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    )
    .expect("parse module");
    let wasm = terrane::wasm::emit_wasm(&module).expect("emit wasm");
    let mut gens = Vec::new();
    gens.extend_from_slice(&1u32.to_le_bytes());
    gens.push(1u8); // IntRange
    gens.extend_from_slice(&10i64.to_le_bytes());
    gens.extend_from_slice(&5i64.to_le_bytes());
    let mut meta = Vec::new();
    meta.extend_from_slice(&1u32.to_le_bytes());
    meta.extend_from_slice(&2u32.to_le_bytes());
    meta.extend_from_slice(b"id");
    meta.extend_from_slice(&0u32.to_le_bytes());
    let mut req = Vec::new();
    req.extend_from_slice(&1_000_000i64.to_le_bytes());
    req.extend_from_slice(&(-1i64).to_le_bytes());
    req.extend_from_slice(&(-1i64).to_le_bytes());
    req.extend_from_slice(&5u32.to_le_bytes());
    req.extend_from_slice(&1i64.to_le_bytes());
    req.push(0u8); // Eq
    req.extend_from_slice(&1u32.to_le_bytes());
    req.extend_from_slice(&1u32.to_le_bytes());
    req.extend_from_slice(b"x");
    req.extend_from_slice(&u32::try_from(gens.len()).unwrap().to_le_bytes());
    req.extend_from_slice(&gens);
    req.extend_from_slice(&6u32.to_le_bytes());
    req.extend_from_slice(b"(id x)");
    req.extend_from_slice(&1u32.to_le_bytes());
    req.extend_from_slice(b"x");
    req.extend_from_slice(&u32::try_from(meta.len()).unwrap().to_le_bytes());
    req.extend_from_slice(&meta);
    let out = terrane::wasm::run_wasm_args(
        terrane::wasm::BOOTSTRAP_CLI_WASM,
        "run_algebraic_property",
        &[
            terrane::wasm::WasmArg::Bytes(&wasm),
            terrane::wasm::WasmArg::Bytes(&req),
        ],
        terrane::wasm::OutputKind::Bytes,
        &terrane::wasm::RunConfig {
            fuel_limit: 100_000_000,
            allowed_effects_mask: Some(2047),
            wasm_exec_typed_module: Some(std::sync::Arc::new(module)),
            ..terrane::wasm::RunConfig::default()
        },
    )
    .expect("run_algebraic_property")
    .output_bytes
    .expect("bytes");
    let text = String::from_utf8_lossy(&out);
    assert!(
        text.contains("empty integer range"),
        "expected empty integer range diagnostic, got: {text:?}"
    );
}

#[test]
fn extremal_budget_stress_catches_worst_case_fuel_and_memory_blowups() {
    // 1. Small examples (n=0, n=5) pass Fuel <= 1,000, but extremal n=500 blows the fuel budget.
    let fuel_spec = parse_spec(
        "# stress_fuel\n## Permissions\n- Only: pure\n## Limits\n- Fuel: <= 1,000\n## Behavior\n### `sum_to(n: int) -> int`\n- Given `0 <= n <= 500`\n- Returns `result >= 0`\n| n | returns |\n| --- | --- |\n| 0 | 0 |\n| 5 | 10 |\n",
    )
    .expect("parse fuel_spec");
    let fuel_mod = parse_module(
        "(module stress_fuel
          (fn sum_to
            (params (val n i64))
            (eff)
            (req (and (ge n 0) (le n 500)))
            (ens (ge result 0))
            (ret i64)
            (body
              (let_mut i 0)
              (let_mut acc 0)
              (while
                (inv (and (ge i 0) (le i n) (ge acc 0)))
                (decreases (sub n i))
                (lt i n)
                (set acc (add acc i))
                (set i (add i 1)))
              (ret acc))))",
    )
    .expect("parse fuel_mod");
    let rep_fuel = verify_module_against_spec(&fuel_spec, &fuel_mod, &VerifyConfig::default());
    assert!(!rep_fuel.passed);
    assert!(
        rep_fuel.failures.iter().any(|f| {
            f.stage == "budget"
                && f.message.contains("exceeding budget max_fuel")
                && f.witness
                    .as_ref()
                    .and_then(|w| w.get("n"))
                    .map(String::as_str)
                    == Some("500")
        }),
        "expected extremal fuel failure at n=500, got: {rep_fuel:#?}"
    );

    // 2. Small example (n=4 -> 32B) passes Memory <= 2 KB, but extremal n=512 (4096B) blows Memory.
    let mem_spec = parse_spec(
        "# stress_mem\n## Permissions\n- Only: alloc\n## Limits\n- Memory: <= 2 KB\n## Behavior\n### `alloc_n(n: int) -> int`\n- Given `0 <= n <= 512`\n- Returns `result == n`\n| n | returns |\n| --- | --- |\n| 4 | 4 |\n",
    )
    .expect("parse mem_spec");
    let mem_mod = parse_module(
        "(module stress_mem
          (fn alloc_n
            (params (val n i64))
            (eff alloc)
            (req (and (ge n 0) (le n 512)))
            (ens (eq result n))
            (ret i64)
            (body (let b (alloc n)) (ret (len b)))))",
    )
    .expect("parse mem_mod");
    let rep_mem = verify_module_against_spec(&mem_spec, &mem_mod, &VerifyConfig::default());
    assert!(!rep_mem.passed);
    assert!(
        rep_mem.failures.iter().any(|f| {
            f.stage == "budget"
                && f.message.contains("exceeding budget max_arena_bytes")
                && f.witness
                    .as_ref()
                    .and_then(|w| w.get("n"))
                    .map(String::as_str)
                    == Some("512")
        }),
        "expected extremal memory failure at n=512, got: {rep_mem:#?}"
    );
}

#[test]
fn extremal_budget_stress_handles_relational_and_bytes_length_bounds() {
    // 3. Relational bounds `0 <= a <= b <= 100` skip invalid (100, 0) and probe valid 3 corners.
    let rel_spec = parse_spec(
        "# stress_rel\n## Permissions\n- Only: pure\n## Limits\n- Fuel: <= 10,000\n## Behavior\n### `span_len(a: int, b: int) -> int`\n- Given `0 <= a and a <= b and b <= 100`\n- Returns `result >= 0`\n| a | b | returns |\n| --- | --- | --- |\n| 2 | 5 | 3 |\n",
    )
    .expect("parse rel_spec");
    let rel_mod = parse_module(
        "(module stress_rel
          (fn span_len
            (params (val a i64) (val b i64))
            (eff)
            (req (and (ge a 0) (le a b) (le b 100)))
            (ens (ge result 0))
            (ret i64)
            (body (ret (sub b a)))))",
    )
    .expect("parse rel_mod");
    let rep_rel = verify_module_against_spec(&rel_spec, &rel_mod, &VerifyConfig::default());
    assert!(rep_rel.passed, "expected rel_spec to pass: {rep_rel:#?}");
    assert_eq!(rep_rel.extremal_probes_passed, 3);

    // 4. Bytes parameter length bound `len(src) <= 512` triggers Memory <= 256 B failure at len=512.
    let bytes_spec = parse_spec(
        "# stress_bytes\n## Permissions\n- Only: alloc\n## Limits\n- Memory: <= 256 B\n## Behavior\n### `clone_len(src: bytes) -> int`\n- Given `len(src) <= 512`\n- Returns `result == len(src)`\n| src | returns |\n| --- | --- |\n| \"hi\" | 2 |\n",
    )
    .expect("parse bytes_spec");
    let bytes_mod = parse_module(
        "(module stress_bytes
          (fn clone_len
            (params (ref src bytes))
            (eff alloc)
            (req (le (len src) 512))
            (ens (eq result (len src)))
            (ret i64)
            (body (let out (alloc_bytes (len src))) (ret (len out)))))",
    )
    .expect("parse bytes_mod");
    let rep_bytes = verify_module_against_spec(&bytes_spec, &bytes_mod, &VerifyConfig::default());
    assert!(!rep_bytes.passed);
    assert!(
        rep_bytes.failures.iter().any(|f| {
            f.stage == "budget"
                && f.message.contains("exceeding budget max_arena_bytes")
                && f.witness
                    .as_ref()
                    .and_then(|w| w.get("src"))
                    .map(String::as_str)
                    == Some("bytes(len=512)")
        }),
        "expected bytes(len=512) memory budget failure, got: {rep_bytes:#?}"
    );
}

#[test]
fn structured_bytes_ascii_buf_fuzzing_and_algebraic_properties() {
    let spec_src = "\
# codec_props

## Permissions
- Only: alloc

## Limits
- Fuel: <= 50,000

## Behavior
### `xor_bytes(src: bytes, key: int) -> bytes`
- Given `len(src) <= 64 and 0 <= key and key <= 255`
- Returns `len(result) == len(src)`
#### Fuzz (30 runs, `s`: ascii(0..=32), `k`: int(0..=25))
- `xor_bytes(xor_bytes(s, k), k) == s`
- `len(xor_bytes(s, k)) == len(s)`

### `fast_sum(src: bytes) -> int`
- Given `len(src) <= 64`
- Returns `result >= 0`
#### Fuzz (25 runs, `s`: bytes(0..=32))
- `fast_sum(s) == ref_sum(s)`
- `fast_sum(s) >= 0`

### `ref_sum(src: bytes) -> int`
- Given `len(src) <= 64`
- Returns `result >= 0`

### `negate_buf(xs: buf) -> buf`
- Given `len(xs) <= 32`
- Returns `len(result) == len(xs)`
#### Fuzz (20 runs, `xs`: buf(0..=16, -50..=50))
- `negate_buf(negate_buf(xs)) == xs`
- `len(negate_buf(xs)) == len(xs)`
";
    let spec = parse_spec(spec_src).expect("parse structured property spec");
    let mod_src = "(module codec_props
      (fn xor_bytes (params (ref src bytes) (val key i64)) (eff alloc)
        (req (and (le (len src) 64) (ge key 0) (le key 255)))
        (ens (eq (len result) (len src))) (ret bytes)
        (body (let n (len src)) (let out (alloc_bytes n)) (let_mut i 0)
          (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)
            (store_u8 out i (bxor (load_u8 src i) key)) (set i (add i 1))) (ret out)))
      (fn fast_sum (params (ref src bytes)) (eff)
        (req (le (len src) 64)) (ens (ge result 0)) (ret i64)
        (body (let n (len src)) (let_mut i 0) (let_mut acc 0)
          (while (inv (and (ge i 0) (le i n) (ge acc 0))) (decreases (sub n i)) (lt i n)
            (set acc (add acc (load_u8 src i))) (set i (add i 1))) (ret acc)))
      (fn ref_sum (params (ref src bytes)) (eff)
        (req (le (len src) 64)) (ens (ge result 0)) (ret i64)
        (body (let n (len src)) (let_mut i n) (let_mut acc 0)
          (while (inv (and (ge i 0) (le i n) (ge acc 0))) (decreases i) (gt i 0)
            (set i (sub i 1)) (set acc (add acc (load_u8 src i)))) (ret acc)))
      (fn negate_buf (params (ref xs buf)) (eff alloc)
        (req (le (len xs) 32)) (ens (eq (len result) (len xs))) (ret buf)
        (body (let n (len xs)) (let out (alloc n)) (let_mut i 0)
          (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)
            (store out i (sub 0 (load xs i))) (set i (add i 1))) (ret out))))";
    let module = parse_module(mod_src).expect("parse codec_props module");
    let rep = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(
        rep.passed,
        "expected all structured properties to pass: {rep:#?}"
    );
    assert_eq!(rep.scenarios_passed, 30 * 2 + 25 * 2 + 20 * 2);
}

#[test]
fn structured_property_falsification_witness_and_invalid_generators() {
    // 1. Buggy round-trip (decodes with `k + 1` instead of `k`) fails with exact input witness.
    let bad_spec = parse_spec(
        "# bad_rt\n## Permissions\n- Only: alloc\n## Behavior\n### `xor_bytes(src: bytes, key: int) -> bytes`\n- Given `len(src) <= 64 and 0 <= key and key <= 254`\n#### Fuzz (20 runs, `s`: ascii(1..=16), `k`: int(1..=10))\n- `xor_bytes(xor_bytes(s, k), k + 1) == s`\n",
    )
    .expect("parse bad_rt");
    let bad_mod = parse_module(
        "(module bad_rt
          (fn xor_bytes (params (ref src bytes) (val key i64)) (eff alloc)
            (req (and (le (len src) 64) (ge key 0) (le key 255))) (ret bytes)
            (body (let n (len src)) (let out (alloc_bytes n)) (let_mut i 0)
              (while (inv (and (ge i 0) (le i n))) (decreases (sub n i)) (lt i n)
                (store_u8 out i (bxor (load_u8 src i) key)) (set i (add i 1))) (ret out))))",
    )
    .expect("parse bad_rt module");
    let bad_rep = verify_module_against_spec(&bad_spec, &bad_mod, &VerifyConfig::default());
    assert!(!bad_rep.passed, "broken round-trip must fail verification");
    assert!(
        bad_rep.failures.iter().any(|f| {
            f.stage == "property"
                && f.message.contains("property falsified")
                && f.witness.as_ref().is_some_and(|w| {
                    w.contains_key("s")
                        && w.contains_key("k")
                        && w.contains_key("lhs")
                        && w.contains_key("rhs")
                        && w.get("seed")
                            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                })
        }),
        "expected property falsification with full witness, got: {bad_rep:#?}"
    );

    // 2. Invalid or retired generator/rule syntax is rejected cleanly at parse time.
    for bad_gen in [
        "# bad1\n## Behavior\n### `f(s: bytes) -> int`\n#### Fuzz (10 runs, `s`: bytes(0..=5000))\n- `f(s) == 0`\n",
        "# bad2\n## Behavior\n### `f(s: bytes) -> int`\n#### Fuzz (10 runs, `s`: unknown(0..=8))\n- `f(s) == 0`\n",
        "# bad3\n## Behavior\n### `f(s: bytes) -> int`\n#### Fuzz (10 runs, `s`: bytes(10..=2))\n- `f(s) == 0`\n",
        "# bad4\n## Behavior\n### `f(s: bytes) -> int`\n#### Fuzz (10 runs, `s`: bytes len `0..=8`)\n- `f(s) == 0`\n",
        "# bad5\n## Behavior\n### `f(s: bytes) -> int`\n#### Fuzz (10 runs, `s`: bytes(0..=8))\n- `f(s)` == `0`\n",
    ] {
        assert!(
            parse_spec(bad_gen).is_err(),
            "expected invalid property generator to fail parsing: {bad_gen}"
        );
    }
}

const BDD_DEMO_SPEC: &str = r"# bdd_demo

BDD-style module demonstrating `## Invariants`, `Given`/`When`/`Returns`, inline tables, and single-tick properties.

## Permissions
- Only: `alloc`

## Limits
- Profile: embedded

## Invariants
- `Counter`: `0 <= val <= max <= 1000000`

## Behavior

### `make_counter(max: int) -> Counter`

Creates a counter at 0 with ceiling `max`.

- Given `0 <= max <= 100`
- Returns `result.val == 0 and result.max == max`

### `bump(c: Counter, delta: int) -> int`

Increments `c.val` by `delta`, clamping at `c.max`, and returns the new value.

- Given `0 <= delta <= 100`
- When `c.val + delta <= c.max`, returns `result == c.val`
- Returns `0 <= result <= c.max`

### `is_non_neg(n: int) -> bool`

Returns true when `n >= 0`.

- When `n >= 0`, returns `result == true`
- When `n < 0`, returns `result == false`

| n | returns |
| --- | --- |
| -1 | false |
| 0 | true |
| 7 | true |

#### Fuzz (10 runs, `n`: int(0..=50))
- `is_non_neg(n)`

### `echo_len(s: string, xs: buf) -> int`

Returns combined length of `s` and `xs`.

- Returns `result == len(s) + len(xs)`

#### Fuzz (10 runs, `s`: ascii(0..=12), `xs`: buf(0..=8, -5..=5))
- `echo_len(s, xs) >= len(s)`
";

#[test]
fn bdd_behavior_given_when_then_invariants_and_single_tick_properties_verify_end_to_end() {
    let spec = parse_spec(BDD_DEMO_SPEC).expect("parse BDD spec");
    assert_eq!(spec.invariants.len(), 1);
    assert_eq!(spec.invariants[0].type_name, "Counter");

    let good_mod = parse_module(
        r"(module bdd_demo
          (struct Counter (field val i64) (field max i64))
          (fn make_counter
            (params (val max i64))
            (eff alloc)
            (ret Counter)
            (body (ret (new Counter 0 max))))
          (fn bump
            (params (mut c Counter) (val delta i64))
            (eff)
            (ret i64)
            (body
              (let next (add (get c val) delta))
              (if (le next (get c max))
                (then (set_field c val next))
                (else (set_field c val (get c max))))
              (ret (get c val))))
          (fn is_non_neg
            (params (val n i64))
            (eff)
            (ret bool)
            (body (ret (ge n 0))))
          (fn echo_len
            (params (ref s bytes) (ref xs buf))
            (eff)
            (ret i64)
            (body (ret (add (len s) (len xs))))))",
    )
    .expect("parse good BDD module");
    let rep = verify_module_against_spec(&spec, &good_mod, &VerifyConfig::default());
    assert!(rep.passed, "expected BDD spec to pass: {rep:#?}");
    assert!(rep.obligations_proved > 0);
    assert!(rep.scenarios_passed >= 23);
}

#[test]
fn struct_invariants_catch_broken_mutation_and_unknown_struct() {
    let spec = parse_spec(BDD_DEMO_SPEC).expect("parse BDD spec");
    let bad_inv_mod = parse_module(
        r"(module bdd_demo
          (struct Counter (field val i64) (field max i64))
          (fn make_counter
            (params (val max i64))
            (eff alloc)
            (ret Counter)
            (body (ret (new Counter 0 max))))
          (fn bump
            (params (mut c Counter) (val delta i64))
            (eff)
            (ret i64)
            (body
              (set_field c val (add (get c val) delta))
              (ret (get c val))))
          (fn is_non_neg
            (params (val n i64))
            (eff)
            (ret bool)
            (body (ret (ge n 0))))
          (fn echo_len
            (params (ref s bytes) (ref xs buf))
            (eff)
            (ret i64)
            (body (ret (add (len s) (len xs))))))",
    )
    .expect("parse bad_inv module");
    let bad_inv_rep = verify_module_against_spec(&spec, &bad_inv_mod, &VerifyConfig::default());
    assert!(
        !bad_inv_rep.passed && bad_inv_rep.failures.iter().any(|f| f.stage == "proof"),
        "expected Z3 to catch struct invariant violation, got: {bad_inv_rep:#?}"
    );

    let bad_struct_spec = parse_spec(
        "# bad_inv\n## Permissions\n- Only: pure\n## Invariants\n- `Ghost`: `x >= 0`\n## Behavior\n### `id(x: int) -> int`\n- Returns `result == x`\n",
    )
    .expect("parse bad_struct_spec");
    let id_mod = parse_module(
        "(module bad_inv (fn id (params (val x i64)) (eff) (ret i64) (body (ret x))))",
    )
    .expect("parse id_mod");
    let bad_struct_rep =
        verify_module_against_spec(&bad_struct_spec, &id_mod, &VerifyConfig::default());
    assert!(
        !bad_struct_rep.passed
            && bad_struct_rep
                .failures
                .iter()
                .any(|f| f.stage == "exports" && f.message.contains("unknown struct 'Ghost'")),
        "expected unknown struct invariant error, got: {bad_struct_rep:#?}"
    );
}
