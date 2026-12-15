//! Pure static extraction of finite `[lo, hi]` parameter & buffer-length domains from
//! `.trn.md` `Given` (`requires`) contracts, plus concrete predicate evaluation.

use crate::ast::ExportSpec;
use std::collections::BTreeMap;
use terrane_ir::{BinOp, Expr, UnOp};
use terrane_wasm::TypedVal;

/// Closed lower/upper integer interval extracted from `requires` clauses.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Domain {
    pub(crate) lo: Option<i64>,
    pub(crate) hi: Option<i64>,
}

impl Domain {
    pub(crate) fn tighten_lo(&mut self, v: i64) {
        self.lo = Some(self.lo.map_or(v, |cur| cur.max(v)));
    }

    pub(crate) fn tighten_hi(&mut self, v: i64) {
        self.hi = Some(self.hi.map_or(v, |cur| cur.min(v)));
    }
}

/// Identifies either a scalar parameter `x` or a buffer/bytes length `len(b)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BoundKey {
    Var(String),
    Len(String),
}

/// Relational ordering constraint between two [`BoundKey`]s.
#[derive(Debug, Clone)]
pub(crate) enum RelConstraint {
    /// `lhs + delta <= rhs` (`delta = 0` for `<=`, `delta = 1` for `<`).
    Le {
        lhs: BoundKey,
        rhs: BoundKey,
        delta: i64,
    },
    /// `lhs == rhs`.
    Eq(BoundKey, BoundKey),
}

/// Extracts constant and relational bounds from a `requires` expression into `domains`/`rels`.
pub(crate) fn extract_bounds(
    expr: &Expr,
    domains: &mut BTreeMap<BoundKey, Domain>,
    rels: &mut Vec<RelConstraint>,
) {
    let Expr::Binary { op, lhs, rhs } = expr else {
        return;
    };
    if *op == BinOp::And {
        extract_bounds(lhs, domains, rels);
        extract_bounds(rhs, domains, rels);
        return;
    }
    if let (Some(key), Some(c)) = (bound_key(lhs), const_int(rhs)) {
        apply_const_bound(domains, &key, *op, c);
        return;
    }
    if let (Some(c), Some(key)) = (const_int(lhs), bound_key(rhs)) {
        if let Some(flipped) = flip_cmp(*op) {
            apply_const_bound(domains, &key, flipped, c);
        }
        return;
    }
    if let (Some(lk), Some(rk)) = (bound_key(lhs), bound_key(rhs)) {
        let rel = match op {
            BinOp::Le => Some(RelConstraint::Le {
                lhs: lk,
                rhs: rk,
                delta: 0,
            }),
            BinOp::Lt => Some(RelConstraint::Le {
                lhs: lk,
                rhs: rk,
                delta: 1,
            }),
            BinOp::Ge => Some(RelConstraint::Le {
                lhs: rk,
                rhs: lk,
                delta: 0,
            }),
            BinOp::Gt => Some(RelConstraint::Le {
                lhs: rk,
                rhs: lk,
                delta: 1,
            }),
            BinOp::Eq => Some(RelConstraint::Eq(lk, rk)),
            _ => None,
        };
        if let Some(r) = rel {
            rels.push(r);
        }
    }
}

/// Propagates transitive relational bounds across `domains`.
pub(crate) fn propagate_relational_bounds(
    domains: &mut BTreeMap<BoundKey, Domain>,
    rels: &[RelConstraint],
) {
    for _ in 0..8 {
        for rel in rels {
            match rel {
                RelConstraint::Le { lhs, rhs, delta } => {
                    if let Some(l_lo) = domains.get(lhs).and_then(|d| d.lo)
                        && let Some(rd) = domains.get_mut(rhs)
                    {
                        rd.tighten_lo(l_lo.saturating_add(*delta));
                    }
                    if let Some(r_hi) = domains.get(rhs).and_then(|d| d.hi)
                        && let Some(ld) = domains.get_mut(lhs)
                    {
                        ld.tighten_hi(r_hi.saturating_sub(*delta));
                    }
                }
                RelConstraint::Eq(a, b) => {
                    sync_equal_domains(domains, a, b);
                }
            }
        }
    }
}

fn sync_equal_domains(domains: &mut BTreeMap<BoundKey, Domain>, a: &BoundKey, b: &BoundKey) {
    let (Some(da), Some(db)) = (domains.get(a).copied(), domains.get(b).copied()) else {
        return;
    };
    if let Some(d) = domains.get_mut(b) {
        if let Some(v) = da.lo {
            d.tighten_lo(v);
        }
        if let Some(v) = da.hi {
            d.tighten_hi(v);
        }
    }
    if let Some(d) = domains.get_mut(a) {
        if let Some(v) = db.lo {
            d.tighten_lo(v);
        }
        if let Some(v) = db.hi {
            d.tighten_hi(v);
        }
    }
}

fn apply_const_bound(domains: &mut BTreeMap<BoundKey, Domain>, key: &BoundKey, op: BinOp, c: i64) {
    let Some(dom) = domains.get_mut(key) else {
        return;
    };
    match op {
        BinOp::Eq => {
            dom.tighten_lo(c);
            dom.tighten_hi(c);
        }
        BinOp::Ge => dom.tighten_lo(c),
        BinOp::Gt => dom.tighten_lo(c.saturating_add(1)),
        BinOp::Le => dom.tighten_hi(c),
        BinOp::Lt => dom.tighten_hi(c.saturating_sub(1)),
        _ => {}
    }
}

fn bound_key(expr: &Expr) -> Option<BoundKey> {
    match expr {
        Expr::Var(name) => Some(BoundKey::Var(name.clone())),
        Expr::BufLen { buf } => match buf.as_ref() {
            Expr::Var(name) => Some(BoundKey::Len(name.clone())),
            _ => None,
        },
        _ => None,
    }
}

fn const_int(expr: &Expr) -> Option<i64> {
    match expr {
        Expr::Int(v) => Some(*v),
        Expr::Int32(v) => Some(i64::from(*v)),
        Expr::Unary { op: UnOp::Neg, arg } => const_int(arg).and_then(i64::checked_neg),
        _ => None,
    }
}

const fn flip_cmp(op: BinOp) -> Option<BinOp> {
    match op {
        BinOp::Eq => Some(BinOp::Eq),
        BinOp::Lt => Some(BinOp::Gt),
        BinOp::Le => Some(BinOp::Ge),
        BinOp::Gt => Some(BinOp::Lt),
        BinOp::Ge => Some(BinOp::Le),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
enum EvalVal {
    Int(i64),
    Bool(bool),
}

/// Evaluates all `exp.requires` predicates on `args`.
/// Returns `Some(true)` if all hold, `Some(false)` if any fails, or `None` if an unsupported expression appears.
pub(crate) fn eval_all_requires(exp: &ExportSpec, args: &[TypedVal]) -> Option<bool> {
    let mut ints = BTreeMap::new();
    let mut bools = BTreeMap::new();
    let mut lens = BTreeMap::new();
    for (p, v) in exp.params.iter().zip(args.iter()) {
        match v {
            TypedVal::I64(n) => {
                ints.insert(p.name.as_str(), *n);
            }
            TypedVal::I32(n) => {
                ints.insert(p.name.as_str(), i64::from(*n));
            }
            TypedVal::Bool(b) => {
                bools.insert(p.name.as_str(), *b);
            }
            TypedVal::Bytes(b) => {
                lens.insert(p.name.as_str(), i64::try_from(b.len()).ok()?);
            }
            TypedVal::Buf(b) => {
                lens.insert(p.name.as_str(), i64::try_from(b.len()).ok()?);
            }
            _ => return None,
        }
    }
    for req in &exp.requires {
        match eval_expr(req, &ints, &bools, &lens)? {
            EvalVal::Bool(true) => {}
            EvalVal::Bool(false) => return Some(false),
            EvalVal::Int(_) => return None,
        }
    }
    Some(true)
}

fn eval_expr(
    expr: &Expr,
    ints: &BTreeMap<&str, i64>,
    bools: &BTreeMap<&str, bool>,
    lens: &BTreeMap<&str, i64>,
) -> Option<EvalVal> {
    match expr {
        Expr::Int(v) => Some(EvalVal::Int(*v)),
        Expr::Int32(v) => Some(EvalVal::Int(i64::from(*v))),
        Expr::Bool(b) => Some(EvalVal::Bool(*b)),
        Expr::Var(name) => ints
            .get(name.as_str())
            .copied()
            .map(EvalVal::Int)
            .or_else(|| bools.get(name.as_str()).copied().map(EvalVal::Bool)),
        Expr::BufLen { buf } => match buf.as_ref() {
            Expr::Var(name) => lens.get(name.as_str()).copied().map(EvalVal::Int),
            _ => None,
        },
        Expr::Unary { op, arg } => match (op, eval_expr(arg, ints, bools, lens)?) {
            (UnOp::Not, EvalVal::Bool(b)) => Some(EvalVal::Bool(!b)),
            (UnOp::Neg, EvalVal::Int(n)) => n.checked_neg().map(EvalVal::Int),
            _ => None,
        },
        Expr::Binary { op, lhs, rhs } => eval_binary(*op, lhs, rhs, ints, bools, lens),
        Expr::Select {
            cond,
            then_val,
            else_val,
        } => match eval_expr(cond, ints, bools, lens)? {
            EvalVal::Bool(true) => eval_expr(then_val, ints, bools, lens),
            EvalVal::Bool(false) => eval_expr(else_val, ints, bools, lens),
            EvalVal::Int(_) => None,
        },
        _ => None,
    }
}

fn eval_binary(
    op: BinOp,
    lhs: &Expr,
    rhs: &Expr,
    ints: &BTreeMap<&str, i64>,
    bools: &BTreeMap<&str, bool>,
    lens: &BTreeMap<&str, i64>,
) -> Option<EvalVal> {
    let lv = eval_expr(lhs, ints, bools, lens)?;
    let rv = eval_expr(rhs, ints, bools, lens)?;
    match (lv, rv) {
        (EvalVal::Int(a), EvalVal::Int(b)) => match op {
            BinOp::Add => a.checked_add(b).map(EvalVal::Int),
            BinOp::Sub => a.checked_sub(b).map(EvalVal::Int),
            BinOp::Mul => a.checked_mul(b).map(EvalVal::Int),
            BinOp::Div => a.checked_div(b).map(EvalVal::Int),
            BinOp::Rem => a.checked_rem(b).map(EvalVal::Int),
            BinOp::Eq => Some(EvalVal::Bool(a == b)),
            BinOp::Ne => Some(EvalVal::Bool(a != b)),
            BinOp::Lt => Some(EvalVal::Bool(a < b)),
            BinOp::Le => Some(EvalVal::Bool(a <= b)),
            BinOp::Gt => Some(EvalVal::Bool(a > b)),
            BinOp::Ge => Some(EvalVal::Bool(a >= b)),
            _ => None,
        },
        (EvalVal::Bool(a), EvalVal::Bool(b)) => match op {
            BinOp::And => Some(EvalVal::Bool(a && b)),
            BinOp::Or => Some(EvalVal::Bool(a || b)),
            BinOp::Implies => Some(EvalVal::Bool(!a || b)),
            BinOp::Eq => Some(EvalVal::Bool(a == b)),
            BinOp::Ne => Some(EvalVal::Bool(a != b)),
            _ => None,
        },
        _ => None,
    }
}
