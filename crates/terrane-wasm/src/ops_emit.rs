//! Pure WebAssembly operator instruction mapping and expression type inference.

use crate::emit::{EmitError, ModuleEmitCtx};
use crate::mem_emit::lookup_struct_field;
use std::collections::BTreeMap;
use terrane_ir::{BinOp, Expr, Type, UnOp};
use wasm_encoder::Instruction as Ins;

pub(crate) const fn binary_wasm_ins(ty: &Type, op: BinOp) -> Ins<'static> {
    match (ty, op) {
        (Type::I32 | Type::Bool, BinOp::Add) => Ins::I32Add,
        (Type::I32 | Type::Bool, BinOp::Sub) => Ins::I32Sub,
        (Type::I32 | Type::Bool, BinOp::Mul) => Ins::I32Mul,
        (Type::I32 | Type::Bool, BinOp::Div) => Ins::I32DivS,
        (Type::I32 | Type::Bool, BinOp::Rem) => Ins::I32RemS,
        (Type::I32, BinOp::Band) | (Type::Bool, BinOp::And) => Ins::I32And,
        (Type::I32, BinOp::Bor) | (Type::Bool, BinOp::Or) => Ins::I32Or,
        (Type::I32, BinOp::Bxor) => Ins::I32Xor,
        (Type::I32, BinOp::Shl) => Ins::I32Shl,
        (Type::I32, BinOp::Shr) => Ins::I32ShrS,
        (Type::I32, BinOp::ShrU) => Ins::I32ShrU,
        (Type::I32 | Type::Bool, BinOp::Eq) => Ins::I32Eq,
        (Type::I32 | Type::Bool, BinOp::Ne) => Ins::I32Ne,
        (Type::I32 | Type::Bool, BinOp::Lt) => Ins::I32LtS,
        (Type::I32 | Type::Bool, BinOp::Le) => Ins::I32LeS,
        (Type::I32 | Type::Bool, BinOp::Gt) => Ins::I32GtS,
        (Type::I32 | Type::Bool, BinOp::Ge) => Ins::I32GeS,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Add) => Ins::I64Add,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Sub) => Ins::I64Sub,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Mul) => Ins::I64Mul,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Div) => Ins::I64DivS,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Rem) => Ins::I64RemS,
        (Type::I64, BinOp::Band) => Ins::I64And,
        (Type::I64, BinOp::Bor) => Ins::I64Or,
        (Type::I64, BinOp::Bxor) => Ins::I64Xor,
        (Type::I64, BinOp::Shl) => Ins::I64Shl,
        (Type::I64, BinOp::Shr) => Ins::I64ShrS,
        (Type::I64, BinOp::ShrU) => Ins::I64ShrU,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Eq) => Ins::I64Eq,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Ne) => Ins::I64Ne,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Lt) => Ins::I64LtS,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Le) => Ins::I64LeS,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Gt) => Ins::I64GtS,
        (Type::I64 | Type::Buf | Type::Bytes | Type::Named(_), BinOp::Ge) => Ins::I64GeS,
        (Type::F64, BinOp::Add) => Ins::F64Add,
        (Type::F64, BinOp::Sub) => Ins::F64Sub,
        (Type::F64, BinOp::Mul) => Ins::F64Mul,
        (Type::F64, BinOp::Div) => Ins::F64Div,
        (Type::F64, BinOp::Eq) => Ins::F64Eq,
        (Type::F64, BinOp::Ne) => Ins::F64Ne,
        (Type::F64, BinOp::Lt) => Ins::F64Lt,
        (Type::F64, BinOp::Le) => Ins::F64Le,
        (Type::F64, BinOp::Gt) => Ins::F64Gt,
        (Type::F64, BinOp::Ge) => Ins::F64Ge,
        _ => Ins::Unreachable,
    }
}

/// Infers the IR type of `expr` during Wasm lowering.
pub(crate) fn infer_expr_type(
    expr: &Expr,
    locals: &BTreeMap<String, (u32, Type)>,
    ctx: &ModuleEmitCtx,
    fn_name: &str,
) -> Result<Type, EmitError> {
    match expr {
        Expr::Int(_)
        | Expr::Load { .. }
        | Expr::LoadU8 { .. }
        | Expr::BufLen { .. }
        | Expr::EnumTag { .. } => Ok(Type::I64),
        Expr::Int32(_) => Ok(Type::I32),
        Expr::Float(_) => Ok(Type::F64),
        Expr::Bool(_) | Expr::IsVariant { .. } => Ok(Type::Bool),
        Expr::Unit => Ok(Type::Unit),
        Expr::Str(_) | Expr::AllocBytes { .. } => Ok(Type::Bytes),
        Expr::Alloc { .. } => Ok(Type::Buf),
        Expr::Var(name) => locals
            .get(name)
            .map(|(_, ty)| ty.clone())
            .or_else(|| ctx.consts.get(name).map(terrane_ir::ConstVal::ty))
            .ok_or_else(|| EmitError::UnknownSymbol {
                function: fn_name.to_owned(),
                name: name.clone(),
            }),
        Expr::Hole(hole) => Err(EmitError::UnresolvedHole {
            function: fn_name.to_owned(),
            hole: hole.clone(),
        }),
        Expr::Unary { op, arg } => match op {
            UnOp::Not => Ok(Type::Bool),
            UnOp::Neg => infer_expr_type(arg, locals, ctx, fn_name),
        },
        Expr::Binary { op, lhs, .. } => {
            if op.is_comparison() || op.is_logical() {
                Ok(Type::Bool)
            } else {
                infer_expr_type(lhs, locals, ctx, fn_name)
            }
        }
        Expr::Select { then_val, .. } | Expr::Race { lhs: then_val, .. } => {
            infer_expr_type(then_val, locals, ctx, fn_name)
        }
        Expr::Call { callee, .. } => {
            ctx.fn_types
                .get(callee)
                .cloned()
                .ok_or_else(|| EmitError::UnknownSymbol {
                    function: fn_name.to_owned(),
                    name: callee.clone(),
                })
        }
        Expr::Host { op, .. } => Ok(op.return_type()),
        Expr::NewStruct { name, .. } => Ok(Type::Named(name.clone())),
        Expr::GetField { target, field } => {
            let Type::Named(sname) = infer_expr_type(target, locals, ctx, fn_name)? else {
                return Ok(Type::I64);
            };
            let (_, fty) = lookup_struct_field(ctx, fn_name, &sname, field)?;
            Ok(fty)
        }
        Expr::MakeEnum { enum_name, .. } => Ok(Type::Named(enum_name.clone())),
    }
}
