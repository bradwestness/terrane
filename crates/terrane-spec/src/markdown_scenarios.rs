//! Markdown example table and `### Fuzz` scenario parsers for `.trnspec.md`.

use crate::ast::{ExportSpec, PropertyScenario, Scenario};
use crate::expr_parser::parse_inline_expr;
use crate::markdown::is_valid_ident;
use crate::markdown_helpers::{extract_code_or_rest, md_err, parse_u64_num};
use crate::parser::SpecParseError;
use terrane_ir::Expr;

#[derive(Debug, Clone)]
pub(crate) struct FuzzHeader {
    pub(crate) seeds: u32,
    pub(crate) var: String,
    pub(crate) lo: i64,
    pub(crate) hi: i64,
}

pub(crate) fn parse_table_header(
    line: &str,
    line_no: usize,
    exp: &ExportSpec,
) -> Result<(), SpecParseError> {
    let cols = split_table_cells(line);
    let expected_len = exp.params.len() + 1;
    if cols.len() != expected_len {
        return Err(md_err(
            line_no,
            format!(
                "example table for '{}' must have {} columns ({:?} + returns), found {}",
                exp.name,
                expected_len,
                exp.params
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>(),
                cols.len()
            ),
        ));
    }
    for (col, param) in cols.iter().zip(exp.params.iter()) {
        if col.trim().trim_matches('`') != param.name {
            return Err(md_err(
                line_no,
                format!(
                    "example table column '{col}' does not match parameter '{}'",
                    param.name
                ),
            ));
        }
    }
    let last = cols[exp.params.len()].trim().trim_matches('`');
    if !last.eq_ignore_ascii_case("returns") && !last.eq_ignore_ascii_case("result") {
        return Err(md_err(
            line_no,
            format!("last example table column must be 'returns' or 'result', got '{last}'"),
        ));
    }
    Ok(())
}

pub(crate) fn parse_table_row(
    line: &str,
    line_no: usize,
    exp: &ExportSpec,
) -> Result<Scenario, SpecParseError> {
    let cols = split_table_cells(line);
    if cols.len() != exp.params.len() + 1 {
        return Err(md_err(
            line_no,
            format!(
                "example row for '{}' has {} column(s), expected {}",
                exp.name,
                cols.len(),
                exp.params.len() + 1
            ),
        ));
    }
    let mut args = Vec::with_capacity(exp.params.len());
    for cell in &cols[..exp.params.len()] {
        args.push(parse_i64_cell(cell, line_no)?);
    }
    let expected = parse_i64_cell(&cols[exp.params.len()], line_no)?;
    Ok(Scenario::AssertEq {
        callee: exp.name.clone(),
        args,
        expected,
    })
}

fn split_table_cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_owned())
        .collect()
}

fn parse_i64_cell(raw: &str, line_no: usize) -> Result<i64, SpecParseError> {
    let digits: String = raw
        .trim()
        .trim_matches('`')
        .chars()
        .filter(|&c| c != '_' && c != ',')
        .collect();
    digits
        .parse::<i64>()
        .map_err(|_| md_err(line_no, format!("invalid integer '{raw}' in example table")))
}

pub(crate) fn parse_fuzz_heading(
    heading: &str,
    line_no: usize,
) -> Result<FuzzHeader, SpecParseError> {
    let Some(open) = heading.find('(') else {
        return Err(md_err(
            line_no,
            "Fuzz heading must be '### Fuzz (<N> runs, `<var>` in `<lo>..=<hi>`)'",
        ));
    };
    let Some(close) = heading.rfind(')') else {
        return Err(md_err(line_no, "unclosed '(' in Fuzz heading"));
    };
    if close < open {
        return Err(md_err(line_no, "malformed parentheses in Fuzz heading"));
    }
    let inner = heading[open + 1..close].trim();
    let Some((runs_part, range_part)) = inner.split_once(',') else {
        return Err(md_err(
            line_no,
            "Fuzz heading must separate runs and range with ','",
        ));
    };

    let runs_num = runs_part
        .split_whitespace()
        .next()
        .ok_or_else(|| md_err(line_no, "missing run count in Fuzz heading"))?;
    let seeds_u64 = parse_u64_num(runs_num, line_no)?;
    let seeds =
        u32::try_from(seeds_u64).map_err(|_| md_err(line_no, "Fuzz run count exceeds u32"))?;

    let range_tokens: Vec<&str> = range_part.split_whitespace().collect();
    if range_tokens.len() < 3 {
        return Err(md_err(
            line_no,
            "Fuzz range must be '`<var>` in `<lo>..=<hi>`' or '`<var>` from <lo> to <hi>'",
        ));
    }
    let var = range_tokens[0].trim_matches('`');
    if !is_valid_ident(var) {
        return Err(md_err(line_no, format!("invalid fuzz variable '{var}'")));
    }

    let (lo, hi) = if range_tokens.len() == 3 && range_tokens[1].eq_ignore_ascii_case("in") {
        parse_range_token(range_tokens[2].trim_matches('`'), line_no)?
    } else if range_tokens.len() == 5
        && range_tokens[1].eq_ignore_ascii_case("from")
        && range_tokens[3].eq_ignore_ascii_case("to")
    {
        let lo = parse_i64_cell(range_tokens[2], line_no)?;
        let hi = parse_i64_cell(range_tokens[4], line_no)?;
        (lo, hi)
    } else {
        return Err(md_err(
            line_no,
            format!("unrecognized fuzz range '{range_part}'"),
        ));
    };

    if lo > hi {
        return Err(md_err(line_no, format!("empty fuzz range {lo}..={hi}")));
    }

    Ok(FuzzHeader {
        seeds,
        var: var.to_owned(),
        lo,
        hi,
    })
}

fn parse_range_token(raw: &str, line_no: usize) -> Result<(i64, i64), SpecParseError> {
    if let Some((a, b)) = raw.split_once("..=") {
        let lo = parse_i64_cell(a, line_no)?;
        let hi = parse_i64_cell(b, line_no)?;
        Ok((lo, hi))
    } else if let Some((a, b)) = raw.split_once("..") {
        let lo = parse_i64_cell(a, line_no)?;
        let hi_excl = parse_i64_cell(b, line_no)?;
        let hi = hi_excl
            .checked_sub(1)
            .ok_or_else(|| md_err(line_no, "range upper bound underflow"))?;
        Ok((lo, hi))
    } else {
        Err(md_err(
            line_no,
            format!("expected '<lo>..=<hi>' or '<lo>..<hi>', got '{raw}'"),
        ))
    }
}

pub(crate) fn parse_fuzz_bullet(
    bullet: &str,
    line_no: usize,
    fuzz: &FuzzHeader,
    expected_callee: &str,
) -> Result<PropertyScenario, SpecParseError> {
    let Some((lhs_raw, rhs_raw)) = split_top_level_eq(bullet) else {
        return Err(md_err(
            line_no,
            "Fuzz rule must be '`fn(args...)` == `oracle_expr`'",
        ));
    };
    let lhs_expr = parse_inline_expr(extract_code_or_rest(lhs_raw), line_no)?;
    let Expr::Call { callee, args } = lhs_expr else {
        return Err(md_err(
            line_no,
            "left side of Fuzz '==' must be a function call `fn(args...)`",
        ));
    };
    if callee != expected_callee {
        return Err(md_err(
            line_no,
            format!(
                "Fuzz rule calls '{callee}', which does not match enclosing function '{expected_callee}'"
            ),
        ));
    }
    let expected = parse_inline_expr(extract_code_or_rest(rhs_raw), line_no)?;
    Ok(PropertyScenario {
        seeds: fuzz.seeds,
        var: fuzz.var.clone(),
        lo: fuzz.lo,
        hi: fuzz.hi,
        callee,
        args,
        expected,
    })
}

fn split_top_level_eq(s: &str) -> Option<(&str, &str)> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut in_ticks = false;
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'`' => in_ticks = !in_ticks,
            b'(' if !in_ticks => depth += 1,
            b')' if !in_ticks => depth = depth.saturating_sub(1),
            b'=' if !in_ticks && depth == 0 && bytes[i + 1] == b'=' => {
                return Some((&s[..i], &s[i + 2..]));
            }
            _ => {}
        }
        i += 1;
    }
    // Fallback for unquoted `fn(args) == expr` where no backticks wrap LHS/RHS.
    let mut depth = 0usize;
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b'=' if depth == 0 && bytes[i + 1] == b'=' => return Some((&s[..i], &s[i + 2..])),
            _ => {}
        }
        i += 1;
    }
    None
}
