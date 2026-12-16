//! `## Constants`, multi-line `### Case` blocks, and capture-avoiding spec-constant
//! substitution backed by Terrane's self-hosted `plate_linker.wasm`
//! (`validate_const_name`, `parse_case_bullet`, `substitute_sexpr_consts`).

use crate::ir::{SExpr, format_sexpr, format_string_atom};
use crate::spec::ast::{
    CaseValue, ExportSpec, Scenario, SpecParseError, TypeInvariant, TypedCallScenario,
};
use crate::spec::markdown_helpers::{md_err, parse_u64_num};
use crate::spec::markdown_values::{
    parse_case_value, parse_int_or_const, parse_stdout_case_value, parse_typed_val_with_consts,
};
use crate::wasm::{
    SelfHostCaseTarget, TypedVal, parse_case_bullet_self_hosted, parse_sexprs,
    substitute_sexpr_consts_self_hosted, validate_const_name_self_hosted,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone)]
pub(crate) struct CaseBuilder {
    label: Option<String>,
    start_line: usize,
    args: Vec<Option<CaseValue>>,
    expected_return: Option<CaseValue>,
    expected_stdout: Option<CaseValue>,
    seed: Option<u64>,
    pending_fence: Option<(SelfHostCaseTarget, usize)>,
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
        let param_names: Vec<&str> = exp.params.iter().map(|p| p.name.as_str()).collect();
        let (target, val_str) = parse_case_bullet_self_hosted(bullet, &param_names)
            .map_err(|e| {
                md_err(
                    line_no,
                    format!("self-hosted case bullet parser failed: {e}"),
                )
            })?
            .map_err(|msg| md_err(line_no, msg))?;

        if target == SelfHostCaseTarget::Seed {
            if self.seed.is_some() {
                return Err(md_err(line_no, "duplicate 'seed' field in '### Case'"));
            }
            self.seed = Some(parse_seed_or_const(&val_str, line_no, consts)?);
            return Ok(());
        }
        if val_str.is_empty() {
            self.pending_fence = Some((target, line_no));
            return Ok(());
        }
        let parsed = match target {
            SelfHostCaseTarget::Stdout => parse_stdout_case_value(&val_str, line_no, consts)?,
            SelfHostCaseTarget::Param(_) | SelfHostCaseTarget::Returns => {
                parse_case_value(&val_str, line_no, consts)?
            }
            SelfHostCaseTarget::Seed => unreachable!(),
        };
        self.assign_target(target, parsed, line_no)
    }

    fn assign_target(
        &mut self,
        target: SelfHostCaseTarget,
        val: CaseValue,
        line_no: usize,
    ) -> Result<(), SpecParseError> {
        match target {
            SelfHostCaseTarget::Param(idx) => {
                if self.args[idx].is_some() {
                    return Err(md_err(line_no, "duplicate parameter field in '### Case'"));
                }
                self.args[idx] = Some(val);
            }
            SelfHostCaseTarget::Returns => {
                if self.expected_return.is_some() {
                    return Err(md_err(line_no, "duplicate 'returns' field in '### Case'"));
                }
                self.expected_return = Some(val);
            }
            SelfHostCaseTarget::Stdout => {
                if self.expected_stdout.is_some() {
                    return Err(md_err(line_no, "duplicate 'stdout' field in '### Case'"));
                }
                self.expected_stdout = Some(val);
            }
            SelfHostCaseTarget::Seed => {}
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
    match validate_const_name_self_hosted(name)
        .map_err(|e| md_err(line_no, format!("self-hosted const validator failed: {e}")))?
    {
        0 => {}
        1 => return Err(md_err(line_no, format!("invalid constant name '{name}'"))),
        _ => {
            return Err(md_err(
                line_no,
                format!("constant name '{name}' is reserved"),
            ));
        }
    }
    if consts.contains_key(name) {
        return Err(md_err(line_no, format!("duplicate constant '{name}'")));
    }
    let val = parse_typed_val_with_consts(val_raw.trim(), line_no, consts)?;
    consts.insert(name.to_owned(), val);
    Ok(())
}

/// Substitutes declared `## Constants` into invariants, export contracts, and `### Property` scenarios
/// via `plate_linker.wasm::substitute_sexpr_consts`.
pub(crate) fn resolve_spec_constants(
    constants: &BTreeMap<String, TypedVal>,
    invariants: &mut [TypeInvariant],
    exports: &mut [ExportSpec],
    scenarios: &mut [Scenario],
) {
    let pairs: Vec<(&str, String)> = constants
        .iter()
        .filter_map(|(k, v)| match v {
            TypedVal::I64(n) => Some((k.as_str(), n.to_string())),
            TypedVal::I32(n) => Some((k.as_str(), n.to_string())),
            TypedVal::Bool(b) => Some((k.as_str(), if *b { "true" } else { "false" }.to_owned())),
            TypedVal::Bytes(b) => std::str::from_utf8(b)
                .ok()
                .map(|s| (k.as_str(), format_string_atom(s))),
            _ => None,
        })
        .collect();
    if pairs.is_empty() {
        return;
    }
    for inv in invariants {
        inv.expr = subst_sexpr(&inv.expr, &pairs, &[]);
    }
    for exp in exports {
        let mut shadowed: BTreeSet<&str> = exp.params.iter().map(|p| p.name.as_str()).collect();
        let req_shad: Vec<&str> = shadowed.iter().copied().collect();
        exp.requires = exp
            .requires
            .iter()
            .map(|e| subst_sexpr(e, &pairs, &req_shad))
            .collect();
        shadowed.insert("result");
        let ens_shad: Vec<&str> = shadowed.into_iter().collect();
        exp.ensures = exp
            .ensures
            .iter()
            .map(|e| subst_sexpr(e, &pairs, &ens_shad))
            .collect();
    }
    for sc in scenarios {
        match sc {
            Scenario::Property(prop) => {
                let shad = [prop.var.as_str()];
                prop.args = prop
                    .args
                    .iter()
                    .map(|e| subst_sexpr(e, &pairs, &shad))
                    .collect();
                prop.expected = subst_sexpr(&prop.expected, &pairs, &shad);
            }
            Scenario::AlgebraicProperty(ap) => {
                let shad: Vec<&str> = ap.vars.iter().map(|v| v.name.as_str()).collect();
                ap.lhs = subst_sexpr(&ap.lhs, &pairs, &shad);
                ap.rhs = subst_sexpr(&ap.rhs, &pairs, &shad);
            }
            _ => {}
        }
    }
}

fn subst_sexpr(expr: &SExpr, pairs: &[(&str, String)], shadowed: &[&str]) -> SExpr {
    let src = format_sexpr(expr);
    let Ok(rewritten) = substitute_sexpr_consts_self_hosted(&src, pairs, shadowed) else {
        return expr.clone();
    };
    if rewritten == src {
        return expr.clone();
    }
    parse_sexprs(&rewritten)
        .ok()
        .and_then(Result::ok)
        .and_then(|mut out| (out.exprs.len() == 1).then(|| out.exprs.remove(0)))
        .unwrap_or_else(|| expr.clone())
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
