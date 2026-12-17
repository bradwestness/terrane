//! Scenario TLV decoders, runtime [`TypedVal`] structural comparison, and
//! fixture-file resolution for executable `.trn.v.md` scenarios.

use crate::ir::{Module, Type};
use crate::spec::ast::{
    AlgebraicPropertyScenario, CaseValue, PropertyScenario, Scenario, ScenarioAssert,
    ScenarioSetup, ScenarioStep, SequenceScenario, SequenceStep, SimulateOp, SimulateScenario,
    SpecParseError, StateMachineScenario, StateMachineTransition, StatefulScenario,
    TopologyDiagram, TopologyEdge, TypedCallScenario,
};
use crate::spec::markdown::{
    canonical_dep_type_name, decode_case_val, decode_case_val_list, md_err, parse_single_sexpr,
    read_opt_str, rt_err,
};
use crate::spec::policy::mask_to_effects;
use crate::wasm::TypedVal;
use crate::wasm::self_host_verify::decode_fuzz_var;
use crate::wasm::tlv::TlvReader;
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

pub(crate) fn decode_scenarios(r: &mut TlvReader<'_>) -> Result<Vec<Scenario>, SpecParseError> {
    let cnt = r.read_u32().map_err(rt_err)?;
    let mut out = Vec::with_capacity(cnt.min(256));
    for _ in 0..cnt {
        out.push(decode_one_scenario(r)?);
    }
    Ok(out)
}

fn decode_one_scenario(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    match r.read_u8().map_err(rt_err)? {
        1 => decode_typed_call(r),
        2 => decode_property(r),
        3 => decode_state_machine(r),
        4 => decode_simulate(r),
        5 => decode_topology(r),
        6 => decode_sequence(r),
        7 => decode_algebraic_property(r),
        8 => decode_stateful_scenario(r),
        k => Err(md_err(1, format!("unknown scenario kind tag {k}"))),
    }
}

fn decode_typed_call(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let callee = r.read_str().map_err(rt_err)?;
    let label = read_opt_str(r)?;
    let args = decode_case_val_list(r)?;
    let expected_return = if r.read_u8().map_err(rt_err)? != 0 {
        Some(decode_case_val(r)?)
    } else {
        None
    };
    let expected_stdout = if r.read_u8().map_err(rt_err)? != 0 {
        Some(decode_case_val(r)?)
    } else {
        None
    };
    let seed = if r.read_u8().map_err(rt_err)? != 0 {
        Some(r.read_u64().map_err(rt_err)?)
    } else {
        None
    };
    Ok(Scenario::TypedCall(TypedCallScenario {
        callee,
        label,
        args,
        expected_return,
        expected_stdout,
        seed,
    }))
}

fn decode_property(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let seeds = u32::try_from(r.read_u32().map_err(rt_err)?).unwrap_or(0);
    let var = r.read_str().map_err(rt_err)?;
    let lo = r.read_i64().map_err(rt_err)?;
    let hi = r.read_i64().map_err(rt_err)?;
    let callee = r.read_str().map_err(rt_err)?;
    let acnt = r.read_u32().map_err(rt_err)?;
    let mut args = Vec::with_capacity(acnt.min(32));
    for _ in 0..acnt {
        args.push(parse_single_sexpr(&r.read_str().map_err(rt_err)?)?);
    }
    let expected = parse_single_sexpr(&r.read_str().map_err(rt_err)?)?;
    Ok(Scenario::Property(PropertyScenario {
        seeds,
        var,
        lo,
        hi,
        callee,
        args,
        expected,
    }))
}

fn decode_state_machine(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let callee = r.read_str().map_err(rt_err)?;
    let initial_states = r.read_str_list().map_err(rt_err)?;
    let terminal_states = r.read_str_list().map_err(rt_err)?;
    let tcnt = r.read_u32().map_err(rt_err)?;
    let mut transitions = Vec::with_capacity(tcnt.min(256));
    for _ in 0..tcnt {
        let from = r.read_str().map_err(rt_err)?;
        let event = r.read_str().map_err(rt_err)?;
        let to = r.read_str().map_err(rt_err)?;
        transitions.push(StateMachineTransition { from, event, to });
    }
    let terminal_check = read_opt_str(r)?;
    let accepted_variant = read_opt_str(r)?;
    let rejected_variant = read_opt_str(r)?;
    Ok(Scenario::StateMachine(StateMachineScenario {
        callee,
        initial_states,
        terminal_states,
        transitions,
        terminal_check,
        accepted_variant,
        rejected_variant,
    }))
}

fn decode_simulate(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let callee = r.read_str().map_err(rt_err)?;
    let seeds = u32::try_from(r.read_u32().map_err(rt_err)?).unwrap_or(0);
    let seed_start = r.read_u64().map_err(rt_err)?;
    let args = decode_case_val_list(r)?;
    let op_tag = r.read_u8().map_err(rt_err)?;
    let op = SimulateOp::from_tag(op_tag)
        .ok_or_else(|| md_err(1, format!("unknown Simulate op tag {op_tag}")))?;
    let expected = decode_case_val(r)?;
    let gcnt = r.read_u32().map_err(rt_err)?;
    let mut givens = Vec::with_capacity(gcnt.min(64));
    for _ in 0..gcnt {
        givens.push(decode_scenario_setup(r)?);
    }
    Ok(Scenario::Simulate(SimulateScenario {
        callee,
        seeds,
        seed_start,
        args,
        op,
        expected,
        givens,
    }))
}

fn decode_topology(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let ecnt = r.read_u32().map_err(rt_err)?;
    let mut edges = Vec::with_capacity(ecnt.min(256));
    for _ in 0..ecnt {
        let from = r.read_str().map_err(rt_err)?;
        let to = r.read_str().map_err(rt_err)?;
        let raw_mask = r.read_u32().map_err(rt_err)?;
        let allow = (raw_mask != u32::MAX as usize)
            .then(|| mask_to_effects(u16::try_from(raw_mask).unwrap_or(0)));
        edges.push(TopologyEdge { from, to, allow });
    }
    Ok(Scenario::Topology(TopologyDiagram { edges }))
}

fn decode_sequence(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let label = read_opt_str(r)?;
    let seed = if r.read_u8().map_err(rt_err)? != 0 {
        Some(r.read_u64().map_err(rt_err)?)
    } else {
        None
    };
    let scnt = r.read_u32().map_err(rt_err)?;
    let mut steps = Vec::with_capacity(scnt.min(64));
    for _ in 0..scnt {
        let callee = r.read_str().map_err(rt_err)?;
        let args = decode_case_val_list(r)?;
        let expected_return = if r.read_u8().map_err(rt_err)? != 0 {
            Some(decode_case_val(r)?)
        } else {
            None
        };
        let expected_stdout = if r.read_u8().map_err(rt_err)? != 0 {
            Some(decode_case_val(r)?)
        } else {
            None
        };
        steps.push(SequenceStep {
            callee,
            args,
            expected_return,
            expected_stdout,
        });
    }
    Ok(Scenario::Sequence(SequenceScenario { label, seed, steps }))
}

fn decode_algebraic_property(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let seeds = u32::try_from(r.read_u32().map_err(rt_err)?).unwrap_or(0);
    let vcnt = r.read_u32().map_err(rt_err)?;
    let mut vars = Vec::with_capacity(vcnt.min(16));
    for _ in 0..vcnt {
        vars.push(decode_fuzz_var(r).map_err(rt_err)?);
    }
    let lhs = parse_single_sexpr(&r.read_str().map_err(rt_err)?)?;
    let op_tag = r.read_u8().map_err(rt_err)?;
    let op = SimulateOp::from_tag(op_tag)
        .ok_or_else(|| md_err(1, format!("unknown AlgebraicProperty op tag {op_tag}")))?;
    let rhs = parse_single_sexpr(&r.read_str().map_err(rt_err)?)?;
    Ok(Scenario::AlgebraicProperty(AlgebraicPropertyScenario {
        seeds,
        vars,
        lhs,
        op,
        rhs,
    }))
}

fn decode_stateful_scenario(r: &mut TlvReader<'_>) -> Result<Scenario, SpecParseError> {
    let owner = r.read_str().map_err(rt_err)?;
    let label = read_opt_str(r)?;
    let gcnt = r.read_u32().map_err(rt_err)?;
    let mut givens = Vec::with_capacity(gcnt.min(64));
    for _ in 0..gcnt {
        givens.push(decode_scenario_setup(r)?);
    }
    let scnt = r.read_u32().map_err(rt_err)?;
    let mut steps = Vec::with_capacity(scnt.min(64));
    for _ in 0..scnt {
        let kind = r.read_u8().map_err(rt_err)?;
        if kind == 1 {
            let delta_ms = r.read_i64().map_err(rt_err)?;
            steps.push(ScenarioStep {
                callee: String::new(),
                args: Vec::new(),
                assertions: Vec::new(),
                advance_clock_ms: Some(delta_ms),
            });
            continue;
        }
        let callee = r.read_str().map_err(rt_err)?;
        let args = decode_case_val_list(r)?;
        let acnt = r.read_u32().map_err(rt_err)?;
        let mut assertions = Vec::with_capacity(acnt.min(64));
        for _ in 0..acnt {
            assertions.push(decode_scenario_assert(r)?);
        }
        steps.push(ScenarioStep {
            callee,
            args,
            assertions,
            advance_clock_ms: None,
        });
    }
    Ok(Scenario::Stateful(StatefulScenario {
        owner,
        label,
        givens,
        steps,
    }))
}

fn decode_scenario_setup(r: &mut TlvReader<'_>) -> Result<ScenarioSetup, SpecParseError> {
    match r.read_u8().map_err(rt_err)? {
        1 => Ok(ScenarioSetup::DbSet {
            key: r.read_str().map_err(rt_err)?,
            value: r.read_bytes().map_err(rt_err)?,
        }),
        2 => Ok(ScenarioSetup::DbAbsent {
            key: r.read_str().map_err(rt_err)?,
        }),
        3 => Ok(ScenarioSetup::FsSet {
            path: r.read_str().map_err(rt_err)?,
            value: r.read_bytes().map_err(rt_err)?,
        }),
        4 => Ok(ScenarioSetup::HttpMock {
            method: r.read_str().map_err(rt_err)?,
            url: r.read_str().map_err(rt_err)?,
            status: u16::try_from(r.read_u16().map_err(rt_err)?).unwrap_or(200),
            body: r.read_bytes().map_err(rt_err)?,
        }),
        5 => Ok(ScenarioSetup::Seed(r.read_u64().map_err(rt_err)?)),
        6 => Ok(ScenarioSetup::Clock(r.read_i64().map_err(rt_err)?)),
        7 => Ok(ScenarioSetup::FsAbsent {
            path: r.read_str().map_err(rt_err)?,
        }),
        t => Err(md_err(1, format!("unknown ScenarioSetup tag {t}"))),
    }
}

fn decode_scenario_assert(r: &mut TlvReader<'_>) -> Result<ScenarioAssert, SpecParseError> {
    match r.read_u8().map_err(rt_err)? {
        1 => Ok(ScenarioAssert::ReturnsEq(decode_case_val(r)?)),
        2 => Ok(ScenarioAssert::ReturnsContains(
            r.read_bytes().map_err(rt_err)?,
        )),
        3 => Ok(ScenarioAssert::StatusEq(
            u16::try_from(r.read_u16().map_err(rt_err)?).unwrap_or(0),
        )),
        4 => Ok(ScenarioAssert::StdoutEq(r.read_str().map_err(rt_err)?)),
        5 => Ok(ScenarioAssert::DbEq {
            key: r.read_str().map_err(rt_err)?,
            value: r.read_bytes().map_err(rt_err)?,
        }),
        6 => Ok(ScenarioAssert::DbAbsent {
            key: r.read_str().map_err(rt_err)?,
        }),
        7 => Ok(ScenarioAssert::FsEq {
            path: r.read_str().map_err(rt_err)?,
            value: r.read_bytes().map_err(rt_err)?,
        }),
        8 => Ok(ScenarioAssert::FsAbsent {
            path: r.read_str().map_err(rt_err)?,
        }),
        9 => Ok(ScenarioAssert::HttpCalled {
            method: r.read_str().map_err(rt_err)?,
            url: r.read_str().map_err(rt_err)?,
        }),
        10 => Ok(ScenarioAssert::HttpCalledWith {
            method: r.read_str().map_err(rt_err)?,
            url: r.read_str().map_err(rt_err)?,
            body: r.read_bytes().map_err(rt_err)?,
        }),
        11 => Ok(ScenarioAssert::HttpNotCalled {
            method: r.read_str().map_err(rt_err)?,
            url: r.read_str().map_err(rt_err)?,
        }),
        12 => Ok(ScenarioAssert::StdoutContains(
            r.read_str().map_err(rt_err)?,
        )),
        t => Err(md_err(1, format!("unknown ScenarioAssert tag {t}"))),
    }
}

/// Resolves an inline [`CaseValue`] or relative fixture file against `roots`.
pub(crate) fn resolve_case_value(cv: &CaseValue, roots: &[PathBuf]) -> Result<TypedVal, String> {
    match cv {
        CaseValue::Val(v) => Ok(v.clone()),
        CaseValue::FileBytes(rel) => read_safe_fixture(rel, roots).map(TypedVal::Bytes),
    }
}

/// Resolves a UTF-8 `stdout` [`CaseValue`] or relative fixture file against `roots`.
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

/// Compares a runtime [`TypedVal`] against an expected spec [`TypedVal`], accounting for
/// scalar integer/bool coercion and structural enum/struct field matching against `module`.
pub(crate) fn typed_vals_match(
    actual: &TypedVal,
    expected: &TypedVal,
    ty: &Type,
    module: &Module,
) -> bool {
    if actual == expected {
        return true;
    }
    match (actual, expected) {
        (TypedVal::I32(a), TypedVal::I64(b)) => i64::from(*a) == *b,
        (TypedVal::Bool(a), TypedVal::I64(b)) => i64::from(*a) == *b,
        (TypedVal::Enum { variant, fields }, TypedVal::I64(tag)) if fields.is_empty() => {
            if let Type::Named(ename) = ty {
                let canon = canonical_dep_type_name(ename);
                if let Some(en) = module.enums.iter().find(|e| e.name == canon)
                    && let Some((idx, _)) = en.variant_index(variant)
                {
                    return i64::try_from(idx).ok() == Some(*tag);
                }
            }
            false
        }
        (
            TypedVal::Enum {
                variant: av,
                fields: af,
            },
            TypedVal::Enum {
                variant: ev,
                fields: ef,
            },
        ) => {
            if av != ev || af.len() != ef.len() {
                return false;
            }
            let field_tys: Vec<Type> = match ty {
                Type::Named(ename) => {
                    let canon = canonical_dep_type_name(ename);
                    module
                        .enums
                        .iter()
                        .find(|e| e.name == canon)
                        .and_then(|en| en.variant_index(av))
                        .map_or_default(|(_, v)| v.fields.clone())
                }
                _ => Vec::new(),
            };
            af.iter().zip(ef.iter()).enumerate().all(|(i, (a, e))| {
                let fty = field_tys.get(i).unwrap_or(&Type::I64);
                typed_vals_match(a, e, fty, module)
            })
        }
        (
            TypedVal::Struct {
                name: an,
                fields: af,
            },
            TypedVal::Struct {
                name: en,
                fields: ef,
            },
        ) => {
            if let (Some(a_name), Some(e_name)) = (an, en)
                && a_name != e_name
            {
                return false;
            }
            if af.len() != ef.len() {
                return false;
            }
            let expected_map: BTreeMap<&str, &TypedVal> =
                ef.iter().map(|(k, v)| (k.as_str(), v)).collect();
            let struct_def = match ty {
                Type::Named(sname) => {
                    let canon = canonical_dep_type_name(sname);
                    module.structs.iter().find(|s| s.name == canon)
                }
                _ => None,
            };
            af.iter().all(|(k, av)| {
                let Some(ev) = expected_map.get(k.as_str()) else {
                    return false;
                };
                let fty = struct_def
                    .and_then(|sd| sd.fields.iter().find(|f| f.name == *k))
                    .map_or(&Type::I64, |f| &f.ty);
                typed_vals_match(av, ev, fty, module)
            })
        }
        _ => false,
    }
}
