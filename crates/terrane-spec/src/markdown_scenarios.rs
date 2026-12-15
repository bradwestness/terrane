//! Markdown example table scenario parser for `.trn.md`.

use crate::ast::{CaseValue, ExportSpec, Scenario, TypedCallScenario};
use crate::markdown_cases::parse_seed_or_const;
use crate::markdown_helpers::md_err;
use crate::markdown_values::{parse_case_value, parse_stdout_case_value, split_table_cells};
use crate::parser::SpecParseError;
use std::collections::BTreeMap;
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
