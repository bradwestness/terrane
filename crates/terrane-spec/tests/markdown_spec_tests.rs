//! Tests for the Executable Markdown (`.trnspec.md`) dialect and chained comparisons.

use terrane_ir::parse_module;
use terrane_spec::{VerifyConfig, export_wit, parse_spec, verify_module_against_spec};

#[test]
fn markdown_spec_verifies_chained_comparisons_tables_fuzz_and_wit() {
    let md = r"
# bounded_math

Explanatory prose paragraphs are ignored by the verifier.

## Permissions
- Only: none

## Limits
- Wasm size: <= 1 KB
- Memory: <= 0 B
- Fuel: <= 500

## `clamp(x: int, lo: int, hi: int) -> int`
- Given `lo <= hi`
- Returns `lo <= result <= hi`

### Examples
| x | lo | hi | returns |
| --- | --- | --- | --- |
| -5 | 0 | 10 | 0 |
| 5 | 0 | 10 | 5 |
| 25 | 0 | 10 | 10 |

### Fuzz (30 runs, `v` from -50 to 50)
- `clamp(v, 0, 10)` == `if v < 0 { 0 } else { if v > 10 { 10 } else { v } }`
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
    assert_eq!(report.scenarios_passed, 35); // 3 table rows + 2 endpoints + 30 fuzz runs

    let wit = export_wit(&spec);
    assert!(wit.contains("export clamp: func(x: s64, lo: s64, hi: s64) -> s64;"));
}

#[test]
fn markdown_spec_enforces_only_permissions_and_anti_cheat_result_param() {
    let md_bad_param = r"
# bad
## `f(result: int) -> int`
- Returns `>= 0`
";
    let err = parse_spec(md_bad_param).expect_err("must reject reserved 'result' param");
    assert!(err.message.contains("reserved"));

    let md_pure = r"
# pure_only
## Permissions
- Only: none
## `f(x: int) -> int`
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
- Only: none
## Permissions
- Only: `alloc`
";
    assert!(parse_spec(dup).is_err());

    let bad_table = r"
# bad_table
## `inc(x: int) -> int`
### Examples
| wrong_col | returns |
| --- | --- |
| 1 | 2 |
";
    assert!(parse_spec(bad_table).is_err());
}

#[test]
fn compact_trnspec_also_supports_chained_comparisons() {
    let spec_src = r"
spec chained v1 {
  capabilities { allow: [] }
  export fn id(n: i64) -> i64
    requires 0 <= n <= 100
    ensures  0 <= result <= 100
}
";
    let mod_src = "(module chained
      (fn id (params (val n i64)) (eff) (ret i64) (body (ret n))))";

    let spec = parse_spec(spec_src).expect("parse");
    let module = parse_module(mod_src).expect("parse");
    let report = verify_module_against_spec(&spec, &module, &VerifyConfig::default());
    assert!(report.passed, "failures: {:?}", report.failures);
}

#[test]
fn markdown_spec_handles_colon_directives_and_rejects_typos_and_unclosed_fences() {
    // Colon syntax (`Given:` / `Returns:`) must be parsed, never silently dropped.
    let with_colons = r"
# colon_ok
## `id(x: int) -> int`
- Given: `x >= 0`
- Returns: `>= 0`
";
    let parsed = parse_spec(with_colons).expect("colon directives should parse");
    assert_eq!(parsed.exports[0].requires.len(), 1);
    assert_eq!(parsed.exports[0].ensures.len(), 1);

    // Typo in a contract bullet must error instead of being silently ignored.
    let typo_bullet = r"
# typo
## `id(x: int) -> int`
- Return `>= 0`
";
    assert!(parse_spec(typo_bullet).is_err());

    // Unclosed code fence must error instead of silently swallowing the rest of the spec.
    let unclosed_fence = r"
# fenced
```
## Permissions
- Only: none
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

    // Fuzz rule calling wrong function name or bullet under `### Examples` must error.
    let wrong_fuzz_callee = r"
# fuzz_mismatch
## `inc(x: int) -> int`
### Fuzz (5 runs, `x` in `0..=10`)
- `other(x)` == `x + 1`
";
    assert!(parse_spec(wrong_fuzz_callee).is_err());

    let bullet_in_examples = r"
# bad_examples
## `inc(x: int) -> int`
### Examples
- `inc(1) == 2`
";
    assert!(parse_spec(bullet_in_examples).is_err());
}
