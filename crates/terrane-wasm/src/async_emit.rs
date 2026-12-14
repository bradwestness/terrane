//! WebAssembly lowering for structured concurrency (`scope`, `join`, and `race`).

use crate::emit::{EmitError, val_type};
use crate::fn_emit::FnEmitter;
use terrane_ir::{Expr, Stmt};
use wasm_encoder::{BlockType, Instruction as Ins, ValType};

/// Imported function indices for the virtual structured-concurrency scheduler intrinsics.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AsyncIntrinsicIndices {
    pub(crate) fork_begin: u32,
    pub(crate) fork_branch: u32,
    pub(crate) join_end: u32,
    pub(crate) race_end: u32,
}

impl FnEmitter<'_> {
    pub(crate) fn emit_scope(
        &mut self,
        body: &[Stmt],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let saved_locals = self.locals.clone();
        self.scope_depth += 1;
        let res = self.emit_stmts(body, out);
        self.scope_depth -= 1;
        self.locals = saved_locals;
        res
    }

    pub(crate) fn emit_join(
        &mut self,
        lhs_name: &str,
        lhs_expr: &Expr,
        rhs_name: &str,
        rhs_expr: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let intr = self.require_async_intrinsics()?;
        let lhs_ty = self.infer_expr_type(lhs_expr)?;
        let rhs_ty = self.infer_expr_type(rhs_expr)?;
        let lhs_local = self.alloc_local(lhs_name, lhs_ty);
        let rhs_local = self.alloc_local(rhs_name, rhs_ty);
        let order_local = self.alloc_temp_local(ValType::I32);

        out.push(Ins::Call(intr.fork_begin));
        out.push(Ins::LocalTee(order_local));
        out.push(Ins::I32Eqz);
        out.push(Ins::If(BlockType::Empty));
        self.block_depth += 1;

        self.emit_expr(lhs_expr, out)?;
        if let Some(idx) = lhs_local {
            out.push(Ins::LocalSet(idx));
        }
        out.push(Ins::Call(intr.fork_branch));
        self.emit_expr(rhs_expr, out)?;
        if let Some(idx) = rhs_local {
            out.push(Ins::LocalSet(idx));
        }

        out.push(Ins::Else);

        self.emit_expr(rhs_expr, out)?;
        if let Some(idx) = rhs_local {
            out.push(Ins::LocalSet(idx));
        }
        out.push(Ins::Call(intr.fork_branch));
        self.emit_expr(lhs_expr, out)?;
        if let Some(idx) = lhs_local {
            out.push(Ins::LocalSet(idx));
        }

        self.block_depth -= 1;
        out.push(Ins::End);
        out.push(Ins::Call(intr.join_end));
        Ok(())
    }

    pub(crate) fn emit_race(
        &mut self,
        lhs: &Expr,
        rhs: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let intr = self.require_async_intrinsics()?;
        let res_ty = self.infer_expr_type(lhs)?;
        let order_local = self.alloc_temp_local(ValType::I32);
        let val_locals =
            val_type(&res_ty).map(|vt| (self.alloc_temp_local(vt), self.alloc_temp_local(vt)));

        out.push(Ins::Call(intr.fork_begin));
        out.push(Ins::LocalTee(order_local));
        out.push(Ins::I32Eqz);
        out.push(Ins::If(BlockType::Empty));
        self.block_depth += 1;

        self.emit_expr(lhs, out)?;
        if let Some((lhs_tmp, _)) = val_locals {
            out.push(Ins::LocalSet(lhs_tmp));
        }
        out.push(Ins::Call(intr.fork_branch));
        self.emit_expr(rhs, out)?;
        if let Some((_, rhs_tmp)) = val_locals {
            out.push(Ins::LocalSet(rhs_tmp));
        }

        out.push(Ins::Else);

        self.emit_expr(rhs, out)?;
        if let Some((_, rhs_tmp)) = val_locals {
            out.push(Ins::LocalSet(rhs_tmp));
        }
        out.push(Ins::Call(intr.fork_branch));
        self.emit_expr(lhs, out)?;
        if let Some((lhs_tmp, _)) = val_locals {
            out.push(Ins::LocalSet(lhs_tmp));
        }

        self.block_depth -= 1;
        out.push(Ins::End);

        if let Some((lhs_tmp, rhs_tmp)) = val_locals {
            out.push(Ins::LocalGet(lhs_tmp));
            out.push(Ins::LocalGet(rhs_tmp));
            out.push(Ins::LocalGet(order_local));
            out.push(Ins::Call(intr.race_end));
            out.push(Ins::I32Eqz);
            out.push(Ins::Select);
        } else {
            out.push(Ins::LocalGet(order_local));
            out.push(Ins::Call(intr.race_end));
            out.push(Ins::Drop);
        }
        Ok(())
    }

    fn require_async_intrinsics(&self) -> Result<AsyncIntrinsicIndices, EmitError> {
        self.ctx
            .async_intrinsics
            .ok_or_else(|| EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: "async.fork_begin".to_owned(),
            })
    }
}
