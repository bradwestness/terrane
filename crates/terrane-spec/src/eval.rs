//! Pure integer/boolean evaluator for property oracle expressions and AST variable substitution.

use std::collections::BTreeMap;
use terrane_ir::{BinOp, Expr, UnOp};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EvalVal {
    Int(i64),
    Bool(bool),
}

pub(crate) fn eval_i64(expr: &Expr, env: &BTreeMap<String, i64>) -> Result<i64, String> {
    match eval_expr(expr, env)? {
        EvalVal::Int(v) => Ok(v),
        EvalVal::Bool(b) => Err(format!("expected integer oracle value, got bool '{b}'")),
    }
}

fn eval_expr(expr: &Expr, env: &BTreeMap<String, i64>) -> Result<EvalVal, String> {
    match expr {
        Expr::Int(v) => Ok(EvalVal::Int(*v)),
        Expr::Int32(v) => Ok(EvalVal::Int(i64::from(*v))),
        Expr::Bool(b) => Ok(EvalVal::Bool(*b)),
        Expr::Var(name) => env
            .get(name)
            .copied()
            .map(EvalVal::Int)
            .ok_or_else(|| format!("unbound variable '{name}' in property expression")),
        Expr::Unary { op, arg } => eval_unary(*op, arg, env),
        Expr::Binary { op, lhs, rhs } => eval_binary(*op, lhs, rhs, env),
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => match eval_expr(cond, env)? {
            EvalVal::Bool(true) => eval_expr(then_val, env),
            EvalVal::Bool(false) => eval_expr(else_val, env),
            EvalVal::Int(_) => Err("select condition must evaluate to bool".to_owned()),
        },
        other => Err(format!(
            "unsupported expression in property oracle: {other:?}"
        )),
    }
}

fn eval_unary(op: UnOp, arg: &Expr, env: &BTreeMap<String, i64>) -> Result<EvalVal, String> {
    match (op, eval_expr(arg, env)?) {
        (UnOp::Not, EvalVal::Bool(b)) => Ok(EvalVal::Bool(!b)),
        (UnOp::Neg, EvalVal::Int(v)) => v
            .checked_neg()
            .map(EvalVal::Int)
            .ok_or_else(|| "integer overflow in negation".to_owned()),
        _ => Err(format!("type mismatch in unary '{op}'")),
    }
}

fn eval_binary(
    op: BinOp,
    lhs: &Expr,
    rhs: &Expr,
    env: &BTreeMap<String, i64>,
) -> Result<EvalVal, String> {
    let l = eval_expr(lhs, env)?;
    let r = eval_expr(rhs, env)?;
    match (op, l, r) {
        (BinOp::Add, EvalVal::Int(a), EvalVal::Int(b)) => a
            .checked_add(b)
            .map(EvalVal::Int)
            .ok_or_else(|| "integer overflow in '+'".to_owned()),
        (BinOp::Sub, EvalVal::Int(a), EvalVal::Int(b)) => a
            .checked_sub(b)
            .map(EvalVal::Int)
            .ok_or_else(|| "integer overflow in '-'".to_owned()),
        (BinOp::Mul, EvalVal::Int(a), EvalVal::Int(b)) => a
            .checked_mul(b)
            .map(EvalVal::Int)
            .ok_or_else(|| "integer overflow in '*'".to_owned()),
        (BinOp::Div, EvalVal::Int(a), EvalVal::Int(b)) => {
            if b == 0 {
                return Err("division by zero in property oracle".to_owned());
            }
            a.checked_div(b)
                .map(EvalVal::Int)
                .ok_or_else(|| "integer overflow in '/'".to_owned())
        }
        (BinOp::Rem, EvalVal::Int(a), EvalVal::Int(b)) => {
            if b == 0 {
                return Err("remainder by zero in property oracle".to_owned());
            }
            a.checked_rem(b)
                .map(EvalVal::Int)
                .ok_or_else(|| "integer overflow in '%'".to_owned())
        }
        (BinOp::Eq, EvalVal::Int(a), EvalVal::Int(b)) => Ok(EvalVal::Bool(a == b)),
        (BinOp::Ne, EvalVal::Int(a), EvalVal::Int(b)) => Ok(EvalVal::Bool(a != b)),
        (BinOp::Lt, EvalVal::Int(a), EvalVal::Int(b)) => Ok(EvalVal::Bool(a < b)),
        (BinOp::Le, EvalVal::Int(a), EvalVal::Int(b)) => Ok(EvalVal::Bool(a <= b)),
        (BinOp::Gt, EvalVal::Int(a), EvalVal::Int(b)) => Ok(EvalVal::Bool(a > b)),
        (BinOp::Ge, EvalVal::Int(a), EvalVal::Int(b)) => Ok(EvalVal::Bool(a >= b)),
        (BinOp::Eq, EvalVal::Bool(a), EvalVal::Bool(b)) => Ok(EvalVal::Bool(a == b)),
        (BinOp::Ne, EvalVal::Bool(a), EvalVal::Bool(b)) => Ok(EvalVal::Bool(a != b)),
        (BinOp::And, EvalVal::Bool(a), EvalVal::Bool(b)) => Ok(EvalVal::Bool(a && b)),
        (BinOp::Or, EvalVal::Bool(a), EvalVal::Bool(b)) => Ok(EvalVal::Bool(a || b)),
        (BinOp::Implies, EvalVal::Bool(a), EvalVal::Bool(b)) => Ok(EvalVal::Bool(!a || b)),
        _ => Err(format!("type mismatch in binary '{op}'")),
    }
}

/// Renames parameter references in `expr` according to `renames` (so spec contracts map cleanly
/// onto implementation parameter names).
pub(crate) fn subst_vars(expr: &Expr, renames: &BTreeMap<String, String>) -> Expr {
    match expr {
        Expr::Var(name) => Expr::Var(renames.get(name).cloned().unwrap_or_else(|| name.clone())),
        Expr::Unary { op, arg } => Expr::Unary {
            op: *op,
            arg: Box::new(subst_vars(arg, renames)),
        },
        Expr::Binary { op, lhs, rhs } => Expr::Binary {
            op: *op,
            lhs: Box::new(subst_vars(lhs, renames)),
            rhs: Box::new(subst_vars(rhs, renames)),
        },
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => Expr::Select {
            cond: Box::new(subst_vars(cond, renames)),
            then_val: Box::new(subst_vars(then_val, renames)),
            else_val: Box::new(subst_vars(else_val, renames)),
        },
        Expr::Call { callee, args } => Expr::Call {
            callee: callee.clone(),
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::Host { op, args } => Expr::Host {
            op: *op,
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::Alloc { count } => Expr::Alloc {
            count: Box::new(subst_vars(count, renames)),
        },
        Expr::AllocBytes { count } => Expr::AllocBytes {
            count: Box::new(subst_vars(count, renames)),
        },
        Expr::Load { buf, index } => Expr::Load {
            buf: Box::new(subst_vars(buf, renames)),
            index: Box::new(subst_vars(index, renames)),
        },
        Expr::LoadU8 { buf, index } => Expr::LoadU8 {
            buf: Box::new(subst_vars(buf, renames)),
            index: Box::new(subst_vars(index, renames)),
        },
        Expr::BufLen { buf } => Expr::BufLen {
            buf: Box::new(subst_vars(buf, renames)),
        },
        Expr::NewStruct { name, args } => Expr::NewStruct {
            name: name.clone(),
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::GetField { target, field } => Expr::GetField {
            target: Box::new(subst_vars(target, renames)),
            field: field.clone(),
        },
        Expr::MakeEnum {
            enum_name,
            variant,
            args,
        } => Expr::MakeEnum {
            enum_name: enum_name.clone(),
            variant: variant.clone(),
            args: args.iter().map(|a| subst_vars(a, renames)).collect(),
        },
        Expr::IsVariant { target, variant } => Expr::IsVariant {
            target: Box::new(subst_vars(target, renames)),
            variant: variant.clone(),
        },
        Expr::EnumTag { target } => Expr::EnumTag {
            target: Box::new(subst_vars(target, renames)),
        },
        literal => literal.clone(),
    }
}

pub(crate) fn sample_range(lo: i64, hi: i64, count: u32, seed: u64) -> Vec<i64> {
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
        if let Ok(off_i128) = i128::try_from(offset)
            && let Ok(val) = i64::try_from(i128::from(lo) + off_i128)
        {
            out.push(val);
        }
    }
    out
}
