//! Comprehensive regression and differential parity tests for Terrane's self-hosted
//! `compiler/bootstrap/spec_values.wasm` pass (table/list splitting, typed value TLV parsing,
//! checked 64-bit S-expr property oracle evaluation, and full-domain xorshift64* sampling).

use terrane::wasm::{
    eval_oracle_sexpr_self_hosted, parse_int_val_self_hosted, parse_value_tlv_self_hosted,
    sample_range_self_hosted, split_table_row_self_hosted, split_top_level_self_hosted,
};

fn reference_sample_range(lo: i64, hi: i64, count: u32, seed: u64) -> Vec<i64> {
    let mut out = vec![lo];
    if hi != lo {
        out.push(hi);
    }
    let span = u128::from(hi.abs_diff(lo)) + 1;
    let mut state = if seed == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        seed
    };
    for _ in 0..count {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let rnd = u128::from(state.wrapping_mul(0x2545_F491_4F6C_DD1D));
        let offset = rnd % span;
        let val = i64::try_from(i128::from(lo) + i128::try_from(offset).expect("off")).expect("v");
        out.push(val);
    }
    out
}

#[test]
fn parse_int_val_covers_signed_and_unsigned_hex_and_decimal_boundaries() {
    assert_eq!(parse_int_val_self_hosted("-0").unwrap(), Some(0));
    assert_eq!(parse_int_val_self_hosted("0X1a").unwrap(), Some(26));
    assert_eq!(
        parse_int_val_self_hosted("0x00000000000000000001").unwrap(),
        Some(1)
    );
    assert_eq!(
        parse_int_val_self_hosted("0000000000000000000042").unwrap(),
        Some(42)
    );
    assert_eq!(
        parse_int_val_self_hosted("-0x8000000000000000").unwrap(),
        Some(i64::MIN)
    );
    assert_eq!(
        parse_int_val_self_hosted("0x8000_0000_0000_0000").unwrap(),
        Some(i64::MIN)
    );
    assert_eq!(
        parse_int_val_self_hosted("0xFFFF_FFFF_FFFF_FFFF").unwrap(),
        Some(-1)
    );
    for bad in [
        "-0x8000000000000001",
        "0x1_0000_0000_0000_0000",
        "0x_",
        "-0x",
        "0x1,000",
        "_1",
        "+42",
        "-",
        "",
    ] {
        assert_eq!(
            parse_int_val_self_hosted(bad).unwrap(),
            None,
            "expected invalid int for '{bad}'"
        );
    }
}

#[test]
fn splitters_enforce_quotes_escapes_delimiter_kinds_and_ascii_contract() {
    assert_eq!(
        split_table_row_self_hosted("| \"a\\\\\" | (a|b) | `x|y` |").unwrap(),
        Ok(vec![
            "\"a\\\\\"".to_owned(),
            "(a|b)".to_owned(),
            "`x|y`".to_owned(),
        ])
    );
    assert_eq!(
        split_top_level_self_hosted("", b',', false).unwrap(),
        Ok(Vec::<String>::new())
    );
    assert_eq!(
        split_top_level_self_hosted("", b',', true).unwrap(),
        Ok(vec![String::new()])
    );
    // Mismatched and unbalanced delimiters must be rejected.
    for bad in ["(1, 2], 3", "([)], 1", "1), 2", "{1)", "\"unterm\\"] {
        assert!(
            split_top_level_self_hosted(bad, b',', false)
                .unwrap()
                .is_err(),
            "expected split_top_level error for '{bad}'"
        );
    }
    // Non-ASCII delimiter must be rejected by the host bridge before entering Wasm.
    assert!(split_top_level_self_hosted("é", 0xC3, false).is_err());
}

#[test]
fn parse_value_tlv_rejects_unescaped_quotes_traversal_and_malformed_enums() {
    for bad in [
        "\"foo\" + \"bar\"",
        "b\"a\" b\"b\"",
        "@file(\"a.txt\") + @file(\"b.txt\")",
        "@file(\"\")",
        "@file(\"a/../b\")",
        "@file(\"a/..\")",
        "@file(\"..\")",
        "@file(\"C:foo\")",
        "@file(\"\\\\abs\")",
        "@file(\"a\\\\..\\\\b\")",
        "@file(\"a\\0b\")",
        "@file(\"\\x2e\\x2e/x\")",
        "@file(\"a\\xffb\")",
        "Some(",
        "Ok(@file(\"a.txt\"))",
        "[1, (2], 3]",
    ] {
        let res = parse_value_tlv_self_hosted(bad).unwrap();
        assert!(res.is_err(), "expected parse_value_tlv error for '{bad}'");
    }
    assert_eq!(
        parse_value_tlv_self_hosted("Some(").unwrap().unwrap_err(),
        "unclosed '(' in enum value"
    );
}

#[test]
fn eval_oracle_covers_checked_arithmetic_and_string_aware_lazy_select() {
    // Boundary non-overflow and exact signed arithmetic.
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(sub -1 x)", "x", i64::MIN).unwrap(),
        Ok(i64::MAX)
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(mul -2 x)", "x", 1 << 62).unwrap(),
        Ok(i64::MIN)
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(mul x 0)", "x", i64::MIN).unwrap(),
        Ok(0)
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(div -7 2)", "x", 0).unwrap(),
        Ok(-3)
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(rem -7 2)", "x", 0).unwrap(),
        Ok(-1)
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(i32 -2147483648)", "x", 0).unwrap(),
        Ok(i64::from(i32::MIN))
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(i32 2147483647)", "x", 0).unwrap(),
        Ok(i64::from(i32::MAX))
    );
    // Lazy select skips divide-by-zero and strings containing spaces/parens/escapes.
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(select (ne x 0) (div 10 x) 0)", "x", 0).unwrap(),
        Ok(0)
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(select true 42 \"a b\")", "x", 0).unwrap(),
        Ok(42)
    );
    assert_eq!(
        eval_oracle_sexpr_self_hosted("(select false (call f \"a\\\" ) b\") 42)", "x", 0).unwrap(),
        Ok(42)
    );
    // Two-string adversarial paren-injection case must evaluate to 42, not 99.
    let adversarial = "(add (select false (call f \"a) 99) (select true 0 (((\") 42) (select true 0 (call g \"))\")))";
    assert_eq!(
        eval_oracle_sexpr_self_hosted(adversarial, "x", 0).unwrap(),
        Ok(42)
    );
    // Overflow, div/rem-by-zero, i32 range, type errors, trailing tokens.
    for bad in [
        "(neg x)",
        "(add x 1)",
        "(sub 0 x)",
        "(mul x -1)",
        "(div x -1)",
        "(rem x -1)",
        "(i32 2147483648)",
        "(i32 -2147483649)",
        "(select 1 2 3)",
        "(add true 1)",
        "(band 1 2)",
        "1 2",
    ] {
        let v = if bad == "(add x 1)" {
            i64::MAX
        } else {
            i64::MIN
        };
        assert!(
            eval_oracle_sexpr_self_hosted(bad, "x", v).unwrap().is_err(),
            "expected oracle error for '{bad}'"
        );
    }
}

#[test]
fn sample_range_matches_reference_u128_across_full_domain_and_max_count() {
    for (lo, hi, count, seed) in [
        (0, 0, 5, 1),
        (i64::MIN, i64::MIN, 3, 0),
        (i64::MAX, i64::MAX, 3, u64::MAX),
        (i64::MIN, i64::MAX, 64, 0),
        (i64::MIN, 0, 64, 42),
        (0, i64::MAX, 64, u64::MAX),
        (-100, 100, 128, 7),
    ] {
        let got = sample_range_self_hosted(lo, hi, count, seed).expect("sample_range");
        let want = reference_sample_range(lo, hi, count, seed);
        assert_eq!(
            got, want,
            "mismatch for {lo}..={hi} count={count} seed={seed}"
        );
    }
    // Maximum contracted count (100_000) must succeed comfortably within O(1) u64_rem fuel budget.
    let max_samples = sample_range_self_hosted(i64::MIN, 0, 100_000, 1).expect("100k samples");
    assert_eq!(max_samples.len(), 100_002);
    assert!(max_samples.iter().all(|&v| v <= 0));

    // Precondition violations must be rejected explicitly by the host bridge.
    assert!(sample_range_self_hosted(10, 5, 3, 1).is_err());
    assert!(sample_range_self_hosted(10, 9, 3, 1).is_err());
    assert!(sample_range_self_hosted(0, 10, 100_001, 1).is_err());
    assert!(sample_range_self_hosted(0, 10, 0x2000_0000, 1).is_err());
}
