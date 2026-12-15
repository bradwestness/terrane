//! Algebraic, round-trip, and differential property runner for
//! `Scenario::AlgebraicProperty` (`#### Property` and structured `bytes`/`ascii`/`buf` `#### Fuzz`).

use crate::ast::{AlgebraicPropertyScenario, Budget, FuzzGen, SimulateOp};
use crate::scenarios::{check_budget_limits, typed_vals_match};
use crate::verify::VerifyFailure;
use std::collections::BTreeMap;
use terrane_ir::{Module, SExpr, Type, parse_int_atom, unescape_string_atom};
use terrane_wasm::{
    RunConfig, SelfHostFuzzGen, TypedVal, generate_fuzz_batch_self_hosted, run_wasm_typed,
};

/// Metrics collected from running an [`AlgebraicPropertyScenario`].
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct PropertyRunStats {
    pub(crate) passed: usize,
    pub(crate) peak_fuel: u64,
    pub(crate) peak_arena_bytes: u32,
}

struct PropCtx<'a> {
    module: &'a Module,
    wasm: &'a [u8],
    run_cfg: &'a RunConfig,
    budget: &'a Budget,
    stats: PropertyRunStats,
    failures: &'a mut Vec<VerifyFailure>,
}

/// Runs `prop` across `prop.seeds` deterministic corpus + mutated inputs.
pub(crate) fn run_algebraic_property(
    prop: &AlgebraicPropertyScenario,
    module: &Module,
    wasm: &[u8],
    run_cfg: &RunConfig,
    budget: &Budget,
    property_seed: u64,
    failures: &mut Vec<VerifyFailure>,
) -> PropertyRunStats {
    let gens: Vec<SelfHostFuzzGen> = prop
        .vars
        .iter()
        .map(|v| match v.generator {
            FuzzGen::IntRange { lo, hi } => SelfHostFuzzGen::IntRange { lo, hi },
            FuzzGen::Bytes { min_len, max_len } => SelfHostFuzzGen::Bytes { min_len, max_len },
            FuzzGen::Ascii { min_len, max_len } => SelfHostFuzzGen::Ascii { min_len, max_len },
            FuzzGen::Buf {
                min_len,
                max_len,
                elem_lo,
                elem_hi,
            } => SelfHostFuzzGen::Buf {
                min_len,
                max_len,
                elem_lo,
                elem_hi,
            },
        })
        .collect();
    let batch = match generate_fuzz_batch_self_hosted(
        &gens,
        prop.seeds,
        property_seed ^ 0xA16E_B4A1_C000_0001,
    ) {
        Ok(b) => b,
        Err(e) => {
            failures.push(VerifyFailure {
                stage: "property".to_owned(),
                message: format!("self-hosted fuzz batch generator failed: {e}"),
                witness: None,
            });
            return PropertyRunStats::default();
        }
    };
    let mut ctx = PropCtx {
        module,
        wasm,
        run_cfg,
        budget,
        stats: PropertyRunStats::default(),
        failures,
    };

    for (run_idx, row) in batch.into_iter().enumerate() {
        let mut env: BTreeMap<String, TypedVal> = BTreeMap::new();
        for (var, val) in prop.vars.iter().zip(row) {
            env.insert(var.name.clone(), val);
        }

        let lhs_val = match eval_prop_expr(&prop.lhs, &env, &mut ctx) {
            Ok(v) => v,
            Err(msg) => {
                ctx.failures.push(VerifyFailure {
                    stage: "property".to_owned(),
                    message: format!("property LHS evaluation failed: {msg}"),
                    witness: Some(format_witness(&env, None, None)),
                });
                return ctx.stats;
            }
        };
        let rhs_val = match eval_prop_expr(&prop.rhs, &env, &mut ctx) {
            Ok(v) => v,
            Err(msg) => {
                ctx.failures.push(VerifyFailure {
                    stage: "property".to_owned(),
                    message: format!("property RHS evaluation failed: {msg}"),
                    witness: Some(format_witness(&env, Some(&lhs_val), None)),
                });
                return ctx.stats;
            }
        };

        if !compare_typed_vals(&lhs_val, prop.op, &rhs_val, module) {
            ctx.failures.push(VerifyFailure {
                stage: "property".to_owned(),
                message: format!(
                    "property falsified on run #{run_idx}: {lhs_val} {} {rhs_val} was false",
                    op_symbol(prop.op)
                ),
                witness: Some(format_witness(&env, Some(&lhs_val), Some(&rhs_val))),
            });
            return ctx.stats;
        }
        ctx.stats.passed += 1;
    }

    ctx.stats
}

fn eval_prop_expr(
    expr: &SExpr,
    env: &BTreeMap<String, TypedVal>,
    ctx: &mut PropCtx<'_>,
) -> Result<TypedVal, String> {
    match expr {
        SExpr::Atom(tok, _) => eval_prop_atom(tok, env, ctx.module),
        SExpr::List(items, _) => {
            let Some(head) = items.first().and_then(SExpr::as_atom) else {
                return Err("empty list expression in property".to_owned());
            };
            let args = &items[1..];
            match head {
                "len" | "load" | "load_u8" | "get" | "is" | "tag" => {
                    eval_prop_access(head, args, env, ctx)
                }
                "not" if args.len() == 1 => match eval_prop_expr(&args[0], env, ctx)? {
                    TypedVal::Bool(b) => Ok(TypedVal::Bool(!b)),
                    other => Err(format!("'not' expects bool, got {other}")),
                },
                "neg" if args.len() == 1 => as_i64(&eval_prop_expr(&args[0], env, ctx)?)?
                    .checked_neg()
                    .map(TypedVal::I64)
                    .ok_or_else(|| "integer negation overflow".to_owned()),
                "select" if args.len() == 3 => match eval_prop_expr(&args[0], env, ctx)? {
                    TypedVal::Bool(true) => eval_prop_expr(&args[1], env, ctx),
                    TypedVal::Bool(false) => eval_prop_expr(&args[2], env, ctx),
                    other => Err(format!("if condition expects bool, got {other}")),
                },
                "call" if !args.is_empty() => {
                    let callee = args[0]
                        .as_atom()
                        .ok_or_else(|| "call target must be an identifier".to_owned())?;
                    eval_prop_call(callee, &args[1..], env, ctx)
                }
                _ => eval_prop_binary(head, args, env, ctx),
            }
        }
    }
}

fn eval_prop_atom(
    tok: &str,
    env: &BTreeMap<String, TypedVal>,
    module: &Module,
) -> Result<TypedVal, String> {
    match tok {
        "true" => Ok(TypedVal::Bool(true)),
        "false" => Ok(TypedVal::Bool(false)),
        "unit" => Ok(TypedVal::Unit),
        s if s.starts_with('"') => unescape_string_atom(s).map(TypedVal::Bytes),
        s => parse_int_atom(s)
            .map_or_else(|| eval_prop_var(s, env, module), |v| Ok(TypedVal::I64(v))),
    }
}

fn eval_prop_var(
    name: &str,
    env: &BTreeMap<String, TypedVal>,
    module: &Module,
) -> Result<TypedVal, String> {
    if let Some(v) = env.get(name) {
        return Ok(v.clone());
    }
    if is_known_enum_variant(module, name, 0) {
        return Ok(TypedVal::Enum {
            variant: name.to_owned(),
            fields: Vec::new(),
        });
    }
    Err(format!("unknown variable '{name}' in property"))
}

fn eval_prop_access(
    head: &str,
    args: &[SExpr],
    env: &BTreeMap<String, TypedVal>,
    ctx: &mut PropCtx<'_>,
) -> Result<TypedVal, String> {
    match (head, args) {
        ("len", [buf]) => match eval_prop_expr(buf, env, ctx)? {
            TypedVal::Bytes(b) => Ok(TypedVal::I64(
                i64::try_from(b.len()).map_err(|_| "bytes len overflow")?,
            )),
            TypedVal::Buf(b) => Ok(TypedVal::I64(
                i64::try_from(b.len()).map_err(|_| "buf len overflow")?,
            )),
            other => Err(format!("len() expects bytes or buf, got {other}")),
        },
        ("load", [buf, index]) => {
            let b = eval_prop_expr(buf, env, ctx)?;
            let idx = as_i64(&eval_prop_expr(index, env, ctx)?)?;
            match b {
                TypedVal::Buf(v) => usize::try_from(idx)
                    .ok()
                    .and_then(|i| v.get(i).copied())
                    .map(TypedVal::I64)
                    .ok_or_else(|| format!("load index {idx} out of bounds")),
                other => Err(format!("load() expects buf, got {other}")),
            }
        }
        ("load_u8", [buf, index]) => {
            let b = eval_prop_expr(buf, env, ctx)?;
            let idx = as_i64(&eval_prop_expr(index, env, ctx)?)?;
            match b {
                TypedVal::Bytes(v) => usize::try_from(idx)
                    .ok()
                    .and_then(|i| v.get(i).copied())
                    .map(|byte| TypedVal::I64(i64::from(byte)))
                    .ok_or_else(|| format!("load_u8 index {idx} out of bounds")),
                other => Err(format!("load_u8() expects bytes, got {other}")),
            }
        }
        ("get", [target, field_expr]) => {
            let field = field_expr
                .as_atom()
                .ok_or_else(|| "field name must be an identifier".to_owned())?;
            match eval_prop_expr(target, env, ctx)? {
                TypedVal::Struct { fields, .. } => fields
                    .into_iter()
                    .find(|(f, _)| f == field)
                    .map(|(_, v)| v)
                    .ok_or_else(|| format!("unknown struct field '{field}'")),
                other => Err(format!("field access '.{field}' on non-struct {other}")),
            }
        }
        ("is", [target, variant_expr]) => {
            let variant = variant_expr
                .as_atom()
                .ok_or_else(|| "variant name must be an identifier".to_owned())?;
            match eval_prop_expr(target, env, ctx)? {
                TypedVal::Enum { variant: v, .. } => Ok(TypedVal::Bool(v == variant)),
                other => Err(format!("is(_, {variant}) on non-enum {other}")),
            }
        }
        ("tag", [target]) => match eval_prop_expr(target, env, ctx)? {
            TypedVal::Enum { variant, .. } => lookup_enum_tag(ctx.module, &variant)
                .map(TypedVal::I64)
                .ok_or_else(|| format!("unknown enum variant '{variant}'")),
            other => Err(format!("tag() on non-enum {other}")),
        },
        _ => Err(format!("invalid arity for '{head}' in property")),
    }
}

fn eval_prop_call(
    callee: &str,
    args: &[SExpr],
    env: &BTreeMap<String, TypedVal>,
    ctx: &mut PropCtx<'_>,
) -> Result<TypedVal, String> {
    let mut vals = Vec::with_capacity(args.len());
    for a in args {
        vals.push(eval_prop_expr(a, env, ctx)?);
    }
    if is_known_enum_variant(ctx.module, callee, vals.len())
        && !ctx.module.functions.iter().any(|f| f.name == callee)
    {
        return Ok(TypedVal::Enum {
            variant: callee.to_owned(),
            fields: vals,
        });
    }
    let res = run_wasm_typed(ctx.wasm, ctx.module, callee, &vals, ctx.run_cfg)
        .map_err(|e| format!("{callee} trapped/failed: {e}"))?;
    ctx.stats.peak_fuel = ctx.stats.peak_fuel.max(res.fuel_consumed);
    ctx.stats.peak_arena_bytes = ctx.stats.peak_arena_bytes.max(res.arena_bytes_used);
    if !check_budget_limits(
        callee,
        res.fuel_consumed,
        res.arena_bytes_used,
        ctx.budget,
        ctx.failures,
    ) {
        return Err(format!("{callee} exceeded resource budget"));
    }
    Ok(res.return_val)
}

fn eval_prop_binary(
    op: &str,
    args: &[SExpr],
    env: &BTreeMap<String, TypedVal>,
    ctx: &mut PropCtx<'_>,
) -> Result<TypedVal, String> {
    if (op == "and" || op == "or") && args.len() >= 2 {
        let mut acc = as_bool(&eval_prop_expr(&args[0], env, ctx)?)?;
        for arg in &args[1..] {
            let v = as_bool(&eval_prop_expr(arg, env, ctx)?)?;
            acc = if op == "and" { acc && v } else { acc || v };
        }
        return Ok(TypedVal::Bool(acc));
    }
    let [lhs, rhs] = args else {
        return Err(format!("unsupported expression '({op} ...)' in property"));
    };
    let lv = eval_prop_expr(lhs, env, ctx)?;
    let rv = eval_prop_expr(rhs, env, ctx)?;
    match op {
        "eq" => Ok(TypedVal::Bool(compare_typed_vals(
            &lv,
            SimulateOp::Eq,
            &rv,
            ctx.module,
        ))),
        "ne" => Ok(TypedVal::Bool(compare_typed_vals(
            &lv,
            SimulateOp::Ne,
            &rv,
            ctx.module,
        ))),
        "implies" => Ok(TypedVal::Bool(!as_bool(&lv)? || as_bool(&rv)?)),
        "lt" => Ok(TypedVal::Bool(as_i64(&lv)? < as_i64(&rv)?)),
        "le" => Ok(TypedVal::Bool(as_i64(&lv)? <= as_i64(&rv)?)),
        "gt" => Ok(TypedVal::Bool(as_i64(&lv)? > as_i64(&rv)?)),
        "ge" => Ok(TypedVal::Bool(as_i64(&lv)? >= as_i64(&rv)?)),
        "add" => as_i64(&lv)?
            .checked_add(as_i64(&rv)?)
            .map(TypedVal::I64)
            .ok_or_else(|| "integer add overflow in property".to_owned()),
        "sub" => as_i64(&lv)?
            .checked_sub(as_i64(&rv)?)
            .map(TypedVal::I64)
            .ok_or_else(|| "integer sub overflow in property".to_owned()),
        "mul" => as_i64(&lv)?
            .checked_mul(as_i64(&rv)?)
            .map(TypedVal::I64)
            .ok_or_else(|| "integer mul overflow in property".to_owned()),
        "div" => as_i64(&lv)?
            .checked_div(as_i64(&rv)?)
            .map(TypedVal::I64)
            .ok_or_else(|| "integer div by zero/overflow in property".to_owned()),
        "rem" => as_i64(&lv)?
            .checked_rem(as_i64(&rv)?)
            .map(TypedVal::I64)
            .ok_or_else(|| "integer rem by zero/overflow in property".to_owned()),
        _ => Err(format!("unsupported binary op '{op}' in property")),
    }
}

fn compare_typed_vals(lhs: &TypedVal, op: SimulateOp, rhs: &TypedVal, module: &Module) -> bool {
    match op {
        SimulateOp::Eq => typed_eq(lhs, rhs, module),
        SimulateOp::Ne => !typed_eq(lhs, rhs, module),
        SimulateOp::Lt => as_i64(lhs)
            .ok()
            .zip(as_i64(rhs).ok())
            .is_some_and(|(a, b)| a < b),
        SimulateOp::Le => as_i64(lhs)
            .ok()
            .zip(as_i64(rhs).ok())
            .is_some_and(|(a, b)| a <= b),
        SimulateOp::Gt => as_i64(lhs)
            .ok()
            .zip(as_i64(rhs).ok())
            .is_some_and(|(a, b)| a > b),
        SimulateOp::Ge => as_i64(lhs)
            .ok()
            .zip(as_i64(rhs).ok())
            .is_some_and(|(a, b)| a >= b),
    }
}

fn typed_eq(lhs: &TypedVal, rhs: &TypedVal, module: &Module) -> bool {
    let ty = match lhs {
        TypedVal::I32(_) => Type::I32,
        TypedVal::Bool(_) => Type::Bool,
        TypedVal::Unit => Type::Unit,
        TypedVal::Bytes(_) => Type::Bytes,
        TypedVal::Buf(_) => Type::Buf,
        TypedVal::Struct { name: Some(n), .. } => Type::Named(n.clone()),
        TypedVal::Struct { name: None, .. } => return lhs == rhs,
        TypedVal::Enum { variant, .. } => module
            .enums
            .iter()
            .find(|e| e.variants.iter().any(|v| v.name == *variant))
            .map_or(Type::I64, |e| Type::Named(e.name.clone())),
        TypedVal::I64(_) => Type::I64,
    };
    typed_vals_match(lhs, rhs, &ty, module)
}

fn is_known_enum_variant(module: &Module, variant: &str, arity: usize) -> bool {
    module.enums.iter().any(|e| {
        e.variants
            .iter()
            .any(|v| v.name == variant && v.fields.len() == arity)
    })
}

fn lookup_enum_tag(module: &Module, variant: &str) -> Option<i64> {
    for e in &module.enums {
        if let Some(idx) = e.variants.iter().position(|v| v.name == variant) {
            return i64::try_from(idx).ok();
        }
    }
    None
}

fn as_i64(v: &TypedVal) -> Result<i64, String> {
    match v {
        TypedVal::I64(n) => Ok(*n),
        TypedVal::I32(n) => Ok(i64::from(*n)),
        other => Err(format!("expected integer, got {other}")),
    }
}

fn as_bool(v: &TypedVal) -> Result<bool, String> {
    match v {
        TypedVal::Bool(b) => Ok(*b),
        other => Err(format!("expected bool, got {other}")),
    }
}

const fn op_symbol(op: SimulateOp) -> &'static str {
    match op {
        SimulateOp::Eq => "==",
        SimulateOp::Ne => "!=",
        SimulateOp::Lt => "<",
        SimulateOp::Le => "<=",
        SimulateOp::Gt => ">",
        SimulateOp::Ge => ">=",
    }
}

fn format_witness(
    env: &BTreeMap<String, TypedVal>,
    lhs: Option<&TypedVal>,
    rhs: Option<&TypedVal>,
) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (k, v) in env {
        map.insert(k.clone(), v.to_string());
    }
    if let Some(l) = lhs {
        map.insert("lhs".to_owned(), l.to_string());
    }
    if let Some(r) = rhs {
        map.insert("rhs".to_owned(), r.to_string());
    }
    map
}
