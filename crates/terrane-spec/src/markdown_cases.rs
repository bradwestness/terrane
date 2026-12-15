//! `## Constants`, multi-line `### Case` blocks, and spec-constant expression substitution
//! for Executable Markdown (`.trn.md`).

use crate::ast::{CaseValue, ExportSpec, Scenario, TypedCallScenario};
use crate::markdown::is_valid_ident;
use crate::markdown_helpers::{md_err, parse_u64_num};
use crate::markdown_values::{
    parse_case_value, parse_int_or_const, parse_stdout_case_value, parse_typed_val_with_consts,
};
use crate::parser::SpecParseError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use terrane_ir::{SExpr, format_string_atom};
use terrane_wasm::TypedVal;

const RESERVED_CONST_NAMES: &[&str] = &[
    "true", "false", "unit", "result", "returns", "stdout", "seed",
];

#[derive(Debug, Clone, Copy)]
pub(crate) enum CaseTarget {
    Param(usize),
    Returns,
    Stdout,
}

#[derive(Debug, Clone)]
pub(crate) struct CaseBuilder {
    label: Option<String>,
    start_line: usize,
    args: Vec<Option<CaseValue>>,
    expected_return: Option<CaseValue>,
    expected_stdout: Option<CaseValue>,
    seed: Option<u64>,
    pending_fence: Option<(CaseTarget, usize)>,
}

impl CaseBuilder {
    pub(crate) fn from_label(label: Option<String>, start_line: usize, param_count: usize) -> Self {
        Self {
            label,
            start_line,
            args: vec![None; param_count],
            expected_return: None,
            expected_stdout: None,
            seed: None,
            pending_fence: None,
        }
    }

    pub(crate) fn apply_fence(
        &mut self,
        raw_body: &str,
        line_no: usize,
    ) -> Result<(), SpecParseError> {
        let Some((target, _)) = self.pending_fence.take() else {
            return Err(md_err(
                line_no,
                "unexpected fenced code block inside '### Case' without a preceding '- <field>:' bullet",
            ));
        };
        let normalized = raw_body.lines().collect::<Vec<_>>().join("\n");
        let val = CaseValue::Val(TypedVal::Bytes(normalized.into_bytes()));
        self.assign_target(target, val, line_no)
    }

    pub(crate) fn handle_bullet(
        &mut self,
        bullet: &str,
        line_no: usize,
        exp: &ExportSpec,
        consts: &BTreeMap<String, TypedVal>,
    ) -> Result<(), SpecParseError> {
        if let Some((_, prev_line)) = self.pending_fence {
            return Err(md_err(
                prev_line,
                "expected fenced code block '```' after empty '- <field>:' bullet in '### Case'",
            ));
        }
        let Some((lhs, rhs)) = bullet.split_once(':') else {
            return Err(md_err(
                line_no,
                format!("'### Case' bullet must use '- <field>: <value>' syntax, got '{bullet}'"),
            ));
        };
        let key = lhs.trim().trim_matches('`');
        let val_str = rhs.trim();

        if key.eq_ignore_ascii_case("seed")
            && !exp
                .params
                .iter()
                .any(|p| p.name.eq_ignore_ascii_case("seed"))
        {
            if self.seed.is_some() {
                return Err(md_err(line_no, "duplicate 'seed' field in '### Case'"));
            }
            let s = parse_seed_or_const(val_str, line_no, consts)?;
            self.seed = Some(s);
            return Ok(());
        }

        let target = if key.eq_ignore_ascii_case("returns") || key.eq_ignore_ascii_case("result") {
            CaseTarget::Returns
        } else if key.eq_ignore_ascii_case("stdout") {
            CaseTarget::Stdout
        } else if let Some(idx) = exp.params.iter().position(|p| p.name == key) {
            CaseTarget::Param(idx)
        } else {
            return Err(md_err(
                line_no,
                format!("unknown field '{key}' in '### Case' for '{}'", exp.name),
            ));
        };

        if val_str.is_empty() {
            self.pending_fence = Some((target, line_no));
            return Ok(());
        }

        let parsed = match target {
            CaseTarget::Stdout => parse_stdout_case_value(val_str, line_no, consts)?,
            CaseTarget::Param(_) | CaseTarget::Returns => {
                parse_case_value(val_str, line_no, consts)?
            }
        };
        self.assign_target(target, parsed, line_no)
    }

    fn assign_target(
        &mut self,
        target: CaseTarget,
        val: CaseValue,
        line_no: usize,
    ) -> Result<(), SpecParseError> {
        match target {
            CaseTarget::Param(idx) => {
                if self.args[idx].is_some() {
                    return Err(md_err(line_no, "duplicate parameter field in '### Case'"));
                }
                self.args[idx] = Some(val);
            }
            CaseTarget::Returns => {
                if self.expected_return.is_some() {
                    return Err(md_err(line_no, "duplicate 'returns' field in '### Case'"));
                }
                self.expected_return = Some(val);
            }
            CaseTarget::Stdout => {
                if self.expected_stdout.is_some() {
                    return Err(md_err(line_no, "duplicate 'stdout' field in '### Case'"));
                }
                self.expected_stdout = Some(val);
            }
        }
        Ok(())
    }

    pub(crate) fn finish(self, exp: &ExportSpec) -> Result<TypedCallScenario, SpecParseError> {
        if let Some((_, prev_line)) = self.pending_fence {
            return Err(md_err(
                prev_line,
                "missing fenced code block '```' after '- <field>:' in '### Case'",
            ));
        }
        let mut args = Vec::with_capacity(exp.params.len());
        for (idx, opt) in self.args.into_iter().enumerate() {
            let Some(val) = opt else {
                return Err(md_err(
                    self.start_line,
                    format!(
                        "'### Case' for '{}' is missing parameter '{}'",
                        exp.name, exp.params[idx].name
                    ),
                ));
            };
            args.push(val);
        }
        if self.expected_return.is_none() && self.expected_stdout.is_none() {
            return Err(md_err(
                self.start_line,
                format!(
                    "'### Case' for '{}' must specify 'returns' or 'stdout'",
                    exp.name
                ),
            ));
        }
        Ok(TypedCallScenario {
            callee: exp.name.clone(),
            label: self.label,
            args,
            expected_return: self.expected_return,
            expected_stdout: self.expected_stdout,
            seed: self.seed,
        })
    }
}

/// Parses a non-negative `seed` literal or integer constant reference.
pub(crate) fn parse_seed_or_const(
    raw: &str,
    line_no: usize,
    consts: &BTreeMap<String, TypedVal>,
) -> Result<u64, SpecParseError> {
    let trimmed = raw.trim().trim_matches('`').trim();
    if let Some(v) = parse_int_or_const(trimmed, consts) {
        return u64::try_from(v)
            .map_err(|_| md_err(line_no, format!("negative seed constant '{trimmed}'")));
    }
    parse_u64_num(trimmed, line_no)
}

/// Hydrates a `## Constants` record emitted by `spec_parser.wasm`.
pub(crate) fn parse_const_entry(
    name: &str,
    val_raw: &str,
    line_no: usize,
    consts: &mut BTreeMap<String, TypedVal>,
) -> Result<(), SpecParseError> {
    if !is_valid_ident(name) {
        return Err(md_err(line_no, format!("invalid constant name '{name}'")));
    }
    if RESERVED_CONST_NAMES
        .iter()
        .any(|r| r.eq_ignore_ascii_case(name))
    {
        return Err(md_err(
            line_no,
            format!("constant name '{name}' is reserved"),
        ));
    }
    if consts.contains_key(name) {
        return Err(md_err(line_no, format!("duplicate constant '{name}'")));
    }
    let val = parse_typed_val_with_consts(val_raw.trim(), line_no, consts)?;
    consts.insert(name.to_owned(), val);
    Ok(())
}

/// Substitutes declared `## Constants` into export contracts and `### Fuzz` scenarios.
pub(crate) fn resolve_spec_constants(
    constants: &BTreeMap<String, TypedVal>,
    exports: &mut [ExportSpec],
    scenarios: &mut [Scenario],
) {
    if constants.is_empty() {
        return;
    }
    for exp in exports {
        let mut shadowed: BTreeSet<String> = exp.params.iter().map(|p| p.name.clone()).collect();
        exp.requires = exp
            .requires
            .iter()
            .map(|e| substitute_expr_consts(e, constants, &shadowed))
            .collect();
        shadowed.insert("result".to_owned());
        exp.ensures = exp
            .ensures
            .iter()
            .map(|e| substitute_expr_consts(e, constants, &shadowed))
            .collect();
    }
    for sc in scenarios {
        match sc {
            Scenario::Property(prop) => {
                let shadowed = BTreeSet::from([prop.var.clone()]);
                prop.args = prop
                    .args
                    .iter()
                    .map(|e| substitute_expr_consts(e, constants, &shadowed))
                    .collect();
                prop.expected = substitute_expr_consts(&prop.expected, constants, &shadowed);
            }
            Scenario::AlgebraicProperty(ap) => {
                let shadowed: BTreeSet<String> = ap.vars.iter().map(|v| v.name.clone()).collect();
                ap.lhs = substitute_expr_consts(&ap.lhs, constants, &shadowed);
                ap.rhs = substitute_expr_consts(&ap.rhs, constants, &shadowed);
            }
            _ => {}
        }
    }
}

/// Substitutes scalar/bytes spec constants into a contract or fuzz `SExpr`, respecting `shadowed` names.
pub(crate) fn substitute_expr_consts(
    expr: &SExpr,
    consts: &BTreeMap<String, TypedVal>,
    shadowed: &BTreeSet<String>,
) -> SExpr {
    if consts.is_empty() {
        return expr.clone();
    }
    match expr {
        SExpr::Atom(name, sp) => {
            if !shadowed.contains(name)
                && let Some(cval) = consts.get(name)
            {
                match cval {
                    TypedVal::I64(v) => return SExpr::Atom(v.to_string(), *sp),
                    TypedVal::I32(v) => return SExpr::Atom(v.to_string(), *sp),
                    TypedVal::Bool(b) => {
                        return SExpr::Atom(if *b { "true" } else { "false" }.to_owned(), *sp);
                    }
                    TypedVal::Bytes(b) => {
                        if let Ok(s) = std::str::from_utf8(b) {
                            return SExpr::Atom(format_string_atom(s), *sp);
                        }
                    }
                    _ => {}
                }
            }
            expr.clone()
        }
        SExpr::List(items, sp) => {
            let Some(head) = items.first().and_then(SExpr::as_atom) else {
                return expr.clone();
            };
            let mut out = Vec::with_capacity(items.len());
            out.push(items[0].clone());
            match head {
                "forall" if items.len() == 5 => {
                    out.push(items[1].clone());
                    out.push(substitute_expr_consts(&items[2], consts, shadowed));
                    out.push(substitute_expr_consts(&items[3], consts, shadowed));
                    let mut inner_shadowed = shadowed.clone();
                    if let Some(var) = items[1].as_atom() {
                        inner_shadowed.insert(var.to_owned());
                    }
                    out.push(substitute_expr_consts(&items[4], consts, &inner_shadowed));
                }
                "call" | "new" | "host" if items.len() >= 2 => {
                    out.push(items[1].clone());
                    for arg in &items[2..] {
                        out.push(substitute_expr_consts(arg, consts, shadowed));
                    }
                }
                "make" if items.len() >= 3 => {
                    out.push(items[1].clone());
                    out.push(items[2].clone());
                    for arg in &items[3..] {
                        out.push(substitute_expr_consts(arg, consts, shadowed));
                    }
                }
                "get" | "is" if items.len() == 3 => {
                    out.push(substitute_expr_consts(&items[1], consts, shadowed));
                    out.push(items[2].clone());
                }
                _ => {
                    for arg in &items[1..] {
                        out.push(substitute_expr_consts(arg, consts, shadowed));
                    }
                }
            }
            SExpr::List(out, *sp)
        }
    }
}

pub(crate) fn resolve_case_value(cv: &CaseValue, roots: &[PathBuf]) -> Result<TypedVal, String> {
    match cv {
        CaseValue::Val(v) => Ok(v.clone()),
        CaseValue::FileBytes(rel) => read_safe_fixture(rel, roots).map(TypedVal::Bytes),
    }
}

pub(crate) fn resolve_case_stdout(cv: &CaseValue, roots: &[PathBuf]) -> Result<String, String> {
    let bytes = match cv {
        CaseValue::Val(TypedVal::Bytes(b)) => b.clone(),
        CaseValue::FileBytes(rel) => read_safe_fixture(rel, roots)?,
        CaseValue::Val(other) => {
            return Err(format!("expected bytes/string for stdout, got {other}"));
        }
    };
    String::from_utf8(bytes).map_err(|_| "stdout fixture is not valid UTF-8".to_owned())
}

fn read_safe_fixture(rel: &str, roots: &[PathBuf]) -> Result<Vec<u8>, String> {
    let p = Path::new(rel);
    if rel.is_empty()
        || p.is_absolute()
        || p.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return Err(format!("unsafe fixture path '{rel}'"));
    }
    let default_roots = [PathBuf::from(".")];
    let search_roots = if roots.is_empty() {
        &default_roots[..]
    } else {
        roots
    };
    for root in search_roots {
        let Ok(canon_root) = std::fs::canonicalize(root) else {
            continue;
        };
        let candidate = root.join(p);
        if !candidate.exists() {
            continue;
        }
        let canon_candidate = std::fs::canonicalize(&candidate)
            .map_err(|e| format!("failed to resolve '{}': {e}", candidate.display()))?;
        if !canon_candidate.starts_with(&canon_root) {
            return Err(format!(
                "unsafe fixture path '{rel}': resolves outside fixture root"
            ));
        }
        if canon_candidate.is_file() {
            return std::fs::read(&canon_candidate)
                .map_err(|e| format!("failed to read '{}': {e}", canon_candidate.display()));
        }
    }
    Err(format!("fixture file '{rel}' not found"))
}
