//! Thin `.trn.v.md` hydration adapters backed by `compiler/bootstrap/spec_values.wasm`
//! (`parse_contract_bullet`, `parse_table_header`, `parse_sm_bullet`, `validate_sm_transitions`).

use crate::ir::{SExpr, Type};
use crate::spec::ast::{
    CaseValue, DepSpec, ExportSpec, ParamSpec, Scenario, SequenceScenario, SequenceStep,
    SpecParseError, StateMachineScenario, StateMachineTransition, TypedCallScenario,
};
use crate::spec::markdown::is_valid_ident;
use crate::spec::markdown_cases::parse_seed_or_const;
use crate::spec::markdown_values::{
    parse_case_value, parse_stdout_case_value, split_table_cells, split_top_level_commas,
};
use crate::spec::policy::mask_to_effects;
use crate::wasm::{
    SelfHostContractDirective, SelfHostSequenceScenario, SelfHostSmBullet, SelfHostSpecExport,
    SelfHostSpecOutput, SelfHostTableCol, TypedVal, lower_inline_expr_self_hosted,
    parse_contract_bullet_self_hosted, parse_sexprs, parse_sm_bullet_self_hosted,
    parse_table_header_self_hosted, validate_sm_transitions_self_hosted,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn md_err(line: usize, msg: impl Into<String>) -> SpecParseError {
    SpecParseError {
        line,
        col: 1,
        message: msg.into(),
    }
}

/// Parses a single standalone infix expression via `orchestrator.wasm::lower_inline_expr`.
pub(crate) fn parse_inline_expr(input: &str, base_line: usize) -> Result<SExpr, SpecParseError> {
    let sexpr_src = lower_inline_expr_self_hosted(input)
        .map_err(|e| md_err(base_line, format!("self-hosted inline expr failed: {e}")))?
        .map_err(|msg| md_err(base_line, msg))?;
    let mut parsed = parse_sexprs(&sexpr_src)
        .map_err(|e| md_err(base_line, format!("self-hosted S-expr parse failed: {e}")))?
        .map_err(|e| md_err(base_line, e.to_string()))?;
    if parsed.exprs.len() != 1 {
        return Err(md_err(
            base_line,
            format!(
                "expected single lowered expression, got {}",
                parsed.exprs.len()
            ),
        ));
    }
    Ok(parsed.exprs.remove(0))
}

pub(crate) fn parse_u64_num(raw: &str, line_no: usize) -> Result<u64, SpecParseError> {
    let clean: String = raw
        .trim()
        .chars()
        .filter(|&c| c != '_' && c != ',')
        .collect();
    clean
        .parse::<u64>()
        .map_err(|_| md_err(line_no, format!("expected unsigned integer, got '{raw}'")))
}

pub(crate) fn is_qualified_type(s: &str) -> bool {
    let Some((ns, ty)) = s.split_once("::") else {
        return false;
    };
    !ns.is_empty()
        && ns.split('/').all(is_valid_ident)
        && is_valid_ident(ty)
        && ty.as_bytes()[0].is_ascii_uppercase()
}

pub(crate) fn canonical_dep_type_name(raw: &str) -> std::borrow::Cow<'_, str> {
    let Some((ns, ty)) = raw.split_once("::") else {
        return std::borrow::Cow::Borrowed(raw);
    };
    if !is_qualified_type(raw) {
        return std::borrow::Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(6 + ns.len() + ty.len());
    out.push_str("Dep_");
    for b in ns.bytes() {
        if b.is_ascii_alphanumeric() {
            out.push(char::from(b));
        } else {
            out.push('_');
        }
    }
    out.push_str("__");
    out.push_str(ty);
    std::borrow::Cow::Owned(out)
}

pub(crate) fn parse_md_type(raw: &str, line_no: usize) -> Result<Type, SpecParseError> {
    match raw.trim() {
        "i32" => Ok(Type::I32),
        "i64" | "int" => Ok(Type::I64),
        "f64" | "float" => Ok(Type::F64),
        "bool" => Ok(Type::Bool),
        "unit" | "void" => Ok(Type::Unit),
        "buf" | "buffer" | "list" => Ok(Type::Buf),
        "bytes" | "string" | "str" | "text" => Ok(Type::Bytes),
        other
            if (is_valid_ident(other) && other.as_bytes()[0].is_ascii_uppercase())
                || is_qualified_type(other) =>
        {
            Ok(Type::Named(other.to_owned()))
        }
        other => Err(md_err(
            line_no,
            format!(
                "unknown type '{other}'; expected int/i64/i32/f64/bool/unit/buf/bytes or Struct/Enum"
            ),
        )),
    }
}

pub(crate) fn extract_code_or_rest(s: &str) -> &str {
    let t = s.trim();
    if let Some(inner) = t.strip_prefix('`').and_then(|v| v.strip_suffix('`')) {
        inner.trim()
    } else {
        t
    }
}

pub(crate) fn parse_contract_bullet(
    bullet: &str,
    line_no: usize,
    exp: &mut ExportSpec,
) -> Result<(), SpecParseError> {
    let dir = parse_contract_bullet_self_hosted(bullet)
        .map_err(|e| md_err(line_no, format!("self-hosted contract bullet failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))?;
    match dir {
        SelfHostContractDirective::Requires(expr) => {
            exp.requires.push(parse_inline_expr(&expr, line_no)?);
        }
        SelfHostContractDirective::Ensures(expr) => {
            exp.ensures.push(parse_inline_expr(&expr, line_no)?);
        }
        SelfHostContractDirective::ParamDoc { name, desc } => {
            let Some(param) = exp.params.iter_mut().find(|p| p.name == name) else {
                return Err(md_err(
                    line_no,
                    format!(
                        "unknown parameter '{name}' in Param bullet for '{}'",
                        exp.name
                    ),
                ));
            };
            param.doc = Some(desc);
        }
    }
    Ok(())
}

pub(crate) fn parse_table_header(
    line: &str,
    line_no: usize,
    exp: &ExportSpec,
) -> Result<Vec<SelfHostTableCol>, SpecParseError> {
    let names: Vec<&str> = exp.params.iter().map(|p| p.name.as_str()).collect();
    parse_table_header_self_hosted(line, &names)
        .map_err(|e| md_err(line_no, format!("self-hosted table header failed: {e}")))?
        .map_err(|msg| md_err(line_no, msg))
}

pub(crate) fn parse_table_row(
    line: &str,
    line_no: usize,
    exp: &ExportSpec,
    columns: &[SelfHostTableCol],
    consts: &BTreeMap<String, TypedVal>,
) -> Result<Scenario, SpecParseError> {
    let cols = split_table_cells(line, line_no)?;
    if cols.len() != columns.len() {
        return Err(md_err(
            line_no,
            format!(
                "example row for '{}' has {} column(s), expected {}",
                exp.name,
                cols.len(),
                columns.len()
            ),
        ));
    }
    let mut args = vec![CaseValue::Val(TypedVal::Unit); exp.params.len()];
    let mut expected_return = None;
    let mut expected_stdout = None;
    let mut seed = None;
    for (cell, kind) in cols.iter().zip(columns.iter()) {
        match *kind {
            SelfHostTableCol::Param(idx) => args[idx] = parse_case_value(cell, line_no, consts)?,
            SelfHostTableCol::Seed => seed = Some(parse_seed_or_const(cell, line_no, consts)?),
            SelfHostTableCol::Returns => {
                expected_return = Some(parse_case_value(cell, line_no, consts)?);
            }
            SelfHostTableCol::Stdout => {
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

#[derive(Debug, Clone)]
pub(crate) struct StateMachineBuilder {
    start_line: usize,
    terminal_check: Option<String>,
    accepted_variant: Option<String>,
    rejected_variant: Option<String>,
    has_diagram: bool,
}

impl StateMachineBuilder {
    pub(crate) const fn new(start_line: usize) -> Self {
        Self {
            start_line,
            terminal_check: None,
            accepted_variant: None,
            rejected_variant: None,
            has_diagram: false,
        }
    }

    pub(crate) const fn mark_diagram(&mut self) {
        self.has_diagram = true;
    }

    pub(crate) fn handle_bullet(
        &mut self,
        bullet: &str,
        line_no: usize,
    ) -> Result<(), SpecParseError> {
        let parsed = parse_sm_bullet_self_hosted(bullet)
            .map_err(|e| md_err(line_no, format!("self-hosted SM bullet failed: {e}")))?
            .map_err(|msg| md_err(line_no, msg))?;
        let (slot, label) = match parsed {
            SelfHostSmBullet::TerminalCheck(v) => (&mut self.terminal_check, ("Terminal check", v)),
            SelfHostSmBullet::Accepted(v) => (&mut self.accepted_variant, ("Accepted", v)),
            SelfHostSmBullet::Rejected(v) => (&mut self.rejected_variant, ("Rejected", v)),
        };
        if slot.is_some() {
            return Err(md_err(
                line_no,
                format!("duplicate '{}' in '### State Machine'", label.0),
            ));
        }
        *slot = Some(label.1);
        Ok(())
    }

    pub(crate) fn finish(
        self,
        exp: &ExportSpec,
        parsed_exp: &SelfHostSpecExport,
    ) -> Result<StateMachineScenario, SpecParseError> {
        let terms: Vec<&str> = parsed_exp
            .mermaid_terminal_states
            .iter()
            .map(String::as_str)
            .collect();
        let edges: Vec<(&str, &str, &str)> = parsed_exp
            .mermaid_transitions
            .iter()
            .map(|t| (t.from.as_str(), t.to.as_str(), t.event.as_str()))
            .collect();
        let expanded =
            validate_sm_transitions_self_hosted(exp.params.len(), self.has_diagram, &terms, &edges)
                .map_err(|e| {
                    md_err(
                        self.start_line,
                        format!("self-hosted SM verify failed: {e}"),
                    )
                })?
                .map_err(|msg| md_err(self.start_line, msg))?;
        let transitions = expanded
            .into_iter()
            .map(|t| StateMachineTransition {
                from: t.from,
                event: t.event,
                to: t.to,
            })
            .collect();
        Ok(StateMachineScenario {
            callee: exp.name.clone(),
            initial_states: parsed_exp.mermaid_initial_states.clone(),
            terminal_states: parsed_exp.mermaid_terminal_states.clone(),
            transitions,
            terminal_check: self.terminal_check,
            accepted_variant: self.accepted_variant,
            rejected_variant: self.rejected_variant,
        })
    }
}

pub(crate) fn hydrate_sequences(
    raw_seqs: &[SelfHostSequenceScenario],
    consts: &BTreeMap<String, TypedVal>,
    scenarios: &mut Vec<Scenario>,
) -> Result<(), SpecParseError> {
    for raw in raw_seqs {
        let seed = match &raw.seed_raw {
            Some((s, line_no)) => Some(parse_seed_or_const(s, *line_no, consts)?),
            None => None,
        };
        let mut steps = Vec::with_capacity(raw.steps.len());
        for st in &raw.steps {
            let raw_args = if st.args_raw.is_empty() {
                Vec::new()
            } else {
                split_top_level_commas(&st.args_raw, st.line_no)?
            };
            let mut args = Vec::with_capacity(raw_args.len());
            for a in &raw_args {
                args.push(parse_case_value(a, st.line_no, consts)?);
            }
            let expected_return = match &st.expected_return_raw {
                Some((r, ln)) => Some(parse_case_value(r, *ln, consts)?),
                None => None,
            };
            let expected_stdout = match &st.expected_stdout_raw {
                Some((r, ln)) => Some(parse_stdout_case_value(r, *ln, consts)?),
                None => None,
            };
            steps.push(SequenceStep {
                callee: st.callee.clone(),
                args,
                expected_return,
                expected_stdout,
            });
        }
        scenarios.push(Scenario::Sequence(SequenceScenario {
            label: raw.label.clone(),
            seed,
            steps,
        }));
    }
    Ok(())
}

pub(crate) fn hydrate_header(
    parsed: &SelfHostSpecOutput,
) -> Result<(Vec<DepSpec>, Vec<ExportSpec>), SpecParseError> {
    let mut deps = Vec::with_capacity(parsed.deps.len());
    let mut seen_deps = BTreeSet::new();
    for d in &parsed.deps {
        if !seen_deps.insert(d.plate.clone()) {
            return Err(md_err(
                1,
                format!("duplicate dependency on plate '{}'", d.plate),
            ));
        }
        let hash = match &d.hash {
            Some(h) => {
                let lc = h.to_ascii_lowercase();
                if lc.len() < 8 || lc.len() > 64 || !lc.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Err(md_err(
                        1,
                        format!("invalid blake3 hash pin '{lc}'; expected 8..64 hex chars"),
                    ));
                }
                Some(lc)
            }
            None => None,
        };
        deps.push(DepSpec {
            plate: d.plate.clone(),
            hash,
            allow: d.allow_mask.map(mask_to_effects),
        });
    }

    let mut exports = Vec::with_capacity(parsed.exports.len());
    let mut seen_exports = BTreeSet::new();
    for e in &parsed.exports {
        if !seen_exports.insert(e.name.clone()) {
            return Err(md_err(
                1,
                format!("duplicate exported function '{}'", e.name),
            ));
        }
        let mut params = Vec::with_capacity(e.params.len());
        let mut seen_params = BTreeSet::new();
        for p in &e.params {
            if !seen_params.insert(p.name.clone()) {
                return Err(md_err(1, format!("duplicate parameter '{}'", p.name)));
            }
            params.push(ParamSpec {
                name: p.name.clone(),
                ty: parse_md_type(&p.ty, 1)?,
                doc: None,
            });
        }
        exports.push(ExportSpec {
            name: e.name.clone(),
            doc: e.doc.clone(),
            params,
            ret: parse_md_type(&e.ret, 1)?,
            requires: Vec::new(),
            ensures: Vec::new(),
        });
    }
    Ok((deps, exports))
}
