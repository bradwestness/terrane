//! Markdown example table and `### Fuzz` scenario parsers for `.trn.md`.

use crate::ast::{CaseValue, ExportSpec, PropertyScenario, Scenario, TypedCallScenario};
use crate::expr_parser::parse_inline_expr;
use crate::markdown::is_valid_ident;
use crate::markdown_cases::parse_seed_or_const;
use crate::markdown_helpers::{extract_code_or_rest, md_err, parse_u64_num};
use crate::markdown_values::{
    parse_case_value, parse_int_or_const, parse_stdout_case_value, split_table_cells,
};
use crate::parser::SpecParseError;
use std::collections::BTreeMap;
use terrane_ir::Expr;
use terrane_wasm::TypedVal;

#[derive(Debug, Clone)]
pub(crate) enum TableCol {
    Param(usize),
    Seed,
    Returns,
    Stdout,
}

#[derive(Debug, Clone)]
pub(crate) struct TableSchema {
    pub(crate) columns: Vec<TableCol>,
}

#[derive(Debug, Clone)]
pub(crate) struct FuzzHeader {
    pub(crate) seeds: u32,
    pub(crate) var: String,
    pub(crate) lo: i64,
    pub(crate) hi: i64,
}

pub(crate) fn is_table_separator(line: &str) -> bool {
    let trimmed = line.trim().trim_matches('|');
    !trimmed.is_empty()
        && trimmed.split('|').all(|cell| {
            let c = cell.trim();
            !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':')
        })
}

pub(crate) fn parse_table_header(
    line: &str,
    line_no: usize,
    exp: &ExportSpec,
) -> Result<TableSchema, SpecParseError> {
    let cols = split_table_cells(line, line_no)?;
    let mut columns = Vec::with_capacity(cols.len());
    let mut next_param = 0usize;
    let mut has_seed = false;
    let mut has_returns = false;
    let mut has_stdout = false;

    for raw_col in &cols {
        let name = raw_col.trim().trim_matches('`');
        if name.eq_ignore_ascii_case("returns") || name.eq_ignore_ascii_case("result") {
            if has_returns {
                return Err(md_err(
                    line_no,
                    "duplicate 'returns'/'result' column in example table",
                ));
            }
            has_returns = true;
            columns.push(TableCol::Returns);
        } else if name.eq_ignore_ascii_case("stdout") {
            if has_stdout {
                return Err(md_err(
                    line_no,
                    "duplicate 'stdout' column in example table",
                ));
            }
            has_stdout = true;
            columns.push(TableCol::Stdout);
        } else if name.eq_ignore_ascii_case("seed")
            && !exp
                .params
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case("seed"))
        {
            if has_seed {
                return Err(md_err(line_no, "duplicate 'seed' column in example table"));
            }
            has_seed = true;
            columns.push(TableCol::Seed);
        } else if let Some(param) = exp.params.get(next_param)
            && param.name == name
        {
            columns.push(TableCol::Param(next_param));
            next_param += 1;
        } else {
            return Err(md_err(
                line_no,
                format!(
                    "example table column '{name}' does not match expected parameter for '{}'",
                    exp.name
                ),
            ));
        }
    }

    if next_param != exp.params.len() {
        return Err(md_err(
            line_no,
            format!(
                "example table for '{}' is missing parameter(s): {:?}",
                exp.name,
                exp.params[next_param..]
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
            ),
        ));
    }
    if !has_returns && !has_stdout {
        return Err(md_err(
            line_no,
            format!(
                "example table for '{}' must include a 'returns'/'result' or 'stdout' column",
                exp.name
            ),
        ));
    }
    Ok(TableSchema { columns })
}

pub(crate) fn parse_table_row(
    line: &str,
    line_no: usize,
    exp: &ExportSpec,
    schema: &TableSchema,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<Scenario, SpecParseError> {
    let cols = split_table_cells(line, line_no)?;
    if cols.len() != schema.columns.len() {
        return Err(md_err(
            line_no,
            format!(
                "example row for '{}' has {} column(s), expected {}",
                exp.name,
                cols.len(),
                schema.columns.len()
            ),
        ));
    }
    let mut args: Vec<CaseValue> = vec![CaseValue::Val(TypedVal::Unit); exp.params.len()];
    let mut expected_return = None;
    let mut expected_stdout = None;
    let mut seed = None;

    for (cell, kind) in cols.iter().zip(schema.columns.iter()) {
        match *kind {
            TableCol::Param(idx) => {
                args[idx] = parse_case_value(cell, line_no, consts)?;
            }
            TableCol::Seed => {
                seed = Some(parse_seed_or_const(cell, line_no, consts)?);
            }
            TableCol::Returns => {
                expected_return = Some(parse_case_value(cell, line_no, consts)?);
            }
            TableCol::Stdout => {
                expected_stdout = Some(parse_stdout_case_value(cell, line_no, consts)?);
            }
        }
    }

    Ok(Scenario::TypedCall(TypedCallScenario {
        callee: exp.name.clone(),
        label: None,
        args,
        expected_return,
        expected_stdout,
        seed,
    }))
}

fn parse_i64_cell(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<i64, SpecParseError> {
    parse_int_or_const(raw, consts)
        .ok_or_else(|| md_err(line_no, format!("invalid integer '{raw}' in example table")))
}

pub(crate) fn parse_fuzz_heading(
    heading: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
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
    let seeds = u32::try_from(seeds_u64)
        .ok()
        .filter(|&n| n <= 100_000)
        .ok_or_else(|| md_err(line_no, "Fuzz run count must be <= 100000"))?;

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
        parse_range_token(range_tokens[2].trim_matches('`'), line_no, consts)?
    } else if range_tokens.len() == 5
        && range_tokens[1].eq_ignore_ascii_case("from")
        && range_tokens[3].eq_ignore_ascii_case("to")
    {
        let lo = parse_i64_cell(range_tokens[2], line_no, consts)?;
        let hi = parse_i64_cell(range_tokens[4], line_no, consts)?;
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

fn parse_range_token(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<(i64, i64), SpecParseError> {
    if let Some((a, b)) = raw.split_once("..=") {
        let lo = parse_i64_cell(a, line_no, consts)?;
        let hi = parse_i64_cell(b, line_no, consts)?;
        Ok((lo, hi))
    } else if let Some((a, b)) = raw.split_once("..") {
        let lo = parse_i64_cell(a, line_no, consts)?;
        let hi_excl = parse_i64_cell(b, line_no, consts)?;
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
