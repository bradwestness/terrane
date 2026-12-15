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
use terrane_ir::Expr;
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
    fence_lines: Vec<String>,
    in_fence: bool,
}

impl CaseBuilder {
    pub(crate) fn new(heading: &str, start_line: usize, param_count: usize) -> Self {
        let label = heading
            .strip_prefix("Case:")
            .or_else(|| heading.strip_prefix("case:"))
            .or_else(|| heading.strip_prefix("Case "))
            .or_else(|| heading.strip_prefix("case "))
            .map(|s| s.trim().trim_matches('`').to_owned())
            .filter(|s| !s.is_empty());
        Self {
            label,
            start_line,
            args: vec![None; param_count],
            expected_return: None,
            expected_stdout: None,
            seed: None,
            pending_fence: None,
            fence_lines: Vec::new(),
            in_fence: false,
        }
    }

    pub(crate) const fn is_capturing_fence(&self) -> bool {
        self.in_fence
    }

    pub(crate) const fn wants_fence(&self) -> bool {
        self.pending_fence.is_some()
    }

    pub(crate) fn open_fence(&mut self) {
        self.in_fence = true;
        self.fence_lines.clear();
    }

    pub(crate) fn push_fence_line(&mut self, raw_line: &str) {
        self.fence_lines.push(raw_line.to_owned());
    }

    pub(crate) fn close_fence(&mut self, line_no: usize) -> Result<(), SpecParseError> {
        self.in_fence = false;
        let Some((target, _)) = self.pending_fence.take() else {
            return Err(md_err(
                line_no,
                "unexpected fenced code block inside '### Case' without a preceding '- <field>:' bullet",
            ));
        };
        let joined = self.fence_lines.join("\n");
        self.fence_lines.clear();
        let val = CaseValue::Val(TypedVal::Bytes(joined.into_bytes()));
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

/// Parses a `## Constants` bullet: `` - `NAME = value` `` or `` - `NAME`: `value` ``.
pub(crate) fn parse_const_bullet(
    bullet: &str,
    line_no: usize,
    consts: &mut BTreeMap<String, TypedVal>,
) -> Result<(), SpecParseError> {
    let cleaned = bullet.trim();
    let stripped = cleaned
        .strip_prefix('`')
        .and_then(|r| r.strip_suffix('`'))
        .unwrap_or(cleaned);
    let split = match (stripped.find('='), cleaned.find(':')) {
        (Some(eq_i), Some(col_i)) if col_i < eq_i && !cleaned[..col_i].contains('"') => {
            cleaned.split_once(':')
        }
        (Some(_), _) => stripped.split_once('='),
        (None, Some(_)) => cleaned.split_once(':'),
        (None, None) => None,
    };
    let Some((lhs, rhs)) = split else {
        return Err(md_err(
            line_no,
            format!("constant bullet must use 'NAME = value' syntax, got '{bullet}'"),
        ));
    };
    let name = lhs.trim().trim_matches('`');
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
    let val = parse_typed_val_with_consts(rhs.trim(), line_no, consts)?;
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

/// Substitutes scalar/bytes spec constants into a contract or fuzz `Expr`, respecting `shadowed` names.
pub(crate) fn substitute_expr_consts(
    expr: &Expr,
    consts: &BTreeMap<String, TypedVal>,
    shadowed: &BTreeSet<String>,
) -> Expr {
    if consts.is_empty() {
        return expr.clone();
    }
    let sub = |e: &Expr| substitute_expr_consts(e, consts, shadowed);
    match expr {
        Expr::Var(name) => {
            if !shadowed.contains(name)
                && let Some(cval) = consts.get(name)
            {
                match cval {
                    TypedVal::I64(v) => return Expr::Int(*v),
                    TypedVal::I32(v) => return Expr::Int32(*v),
                    TypedVal::Bool(b) => return Expr::Bool(*b),
                    TypedVal::Bytes(b) => {
                        if let Ok(s) = std::str::from_utf8(b) {
                            return Expr::Str(s.to_owned());
                        }
                    }
                    _ => {}
                }
            }
            Expr::Var(name.clone())
        }
        Expr::Unary { op, arg } => Expr::Unary {
            op: *op,
            arg: Box::new(sub(arg)),
        },
        Expr::Binary { op, lhs, rhs } => Expr::Binary {
            op: *op,
            lhs: Box::new(sub(lhs)),
            rhs: Box::new(sub(rhs)),
        },
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => Expr::Select {
            cond: Box::new(sub(cond)),
            then_val: Box::new(sub(then_val)),
            else_val: Box::new(sub(else_val)),
        },
        Expr::Call { callee, args } => Expr::Call {
            callee: callee.clone(),
            args: args.iter().map(sub).collect(),
        },
        Expr::BufLen { buf } => Expr::BufLen {
            buf: Box::new(sub(buf)),
        },
        Expr::Load { buf, index } => Expr::Load {
            buf: Box::new(sub(buf)),
            index: Box::new(sub(index)),
        },
        Expr::LoadU8 { buf, index } => Expr::LoadU8 {
            buf: Box::new(sub(buf)),
            index: Box::new(sub(index)),
        },
        Expr::ForAll { var, lo, hi, body } => {
            let mut inner_shadowed = shadowed.clone();
            inner_shadowed.insert(var.clone());
            Expr::ForAll {
                var: var.clone(),
                lo: Box::new(sub(lo)),
                hi: Box::new(sub(hi)),
                body: Box::new(substitute_expr_consts(body, consts, &inner_shadowed)),
            }
        }
        Expr::IsVariant { target, variant } => Expr::IsVariant {
            target: Box::new(sub(target)),
            variant: variant.clone(),
        },
        Expr::GetField { target, field } => Expr::GetField {
            target: Box::new(sub(target)),
            field: field.clone(),
        },
        Expr::EnumTag { target } => Expr::EnumTag {
            target: Box::new(sub(target)),
        },
        other => other.clone(),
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
