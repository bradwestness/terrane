//! Per-function Wasm instruction lowering (structured control flow, arithmetic, linear-memory arenas).

use crate::emit::{EmitError, ModuleEmitCtx, val_type};
use crate::mem_emit::{emit_bump_alloc_with_grow, emit_unpack_ptr, mem0};
use crate::ops_emit::{binary_wasm_ins, infer_expr_type};
use std::collections::BTreeMap;
use terrane_ir::{BinOp, ConstVal, Expr, Function, Stmt, Type, UnOp};
use wasm_encoder::{BlockType, Function as WasmFn, Instruction as Ins, ValType};

pub(crate) fn emit_function(func: &Function, ctx: &ModuleEmitCtx) -> Result<WasmFn, EmitError> {
    let mut emitter = FnEmitter::new(func, ctx);
    let mut instructions = Vec::new();
    emitter.emit_stmts(&func.body, &mut instructions)?;

    if !matches!(instructions.last(), Some(Ins::Return | Ins::Unreachable))
        && val_type(&func.ret).is_some()
    {
        instructions.push(Ins::Unreachable);
    }
    instructions.push(Ins::End);

    let mut wasm_fn = WasmFn::new_with_locals_types(emitter.extra_locals);
    for ins in instructions {
        wasm_fn.instruction(&ins);
    }
    Ok(wasm_fn)
}

pub(crate) struct FnEmitter<'a> {
    pub(crate) func: &'a Function,
    pub(crate) ctx: &'a ModuleEmitCtx,
    pub(crate) locals: BTreeMap<String, (u32, Type)>,
    pub(crate) extra_locals: Vec<ValType>,
    pub(crate) next_local: u32,
    pub(crate) scratch_i64_a: u32,
    pub(crate) scratch_i32_ptr: u32,
    pub(crate) scratch_i32_end: u32,
    pub(crate) block_depth: u32,
    pub(crate) scope_depth: u32,
    pub(crate) loop_stack: Vec<u32>,
}

impl<'a> FnEmitter<'a> {
    fn new(func: &'a Function, ctx: &'a ModuleEmitCtx) -> Self {
        let mut locals = BTreeMap::new();
        let mut next_local = 0u32;
        for p in &func.params {
            if val_type(&p.ty).is_some() {
                locals.insert(p.name.clone(), (next_local, p.ty.clone()));
                next_local += 1;
            }
        }
        let mut extra_locals = Vec::new();
        let scratch_i64_a = next_local;
        extra_locals.push(ValType::I64);
        next_local += 1;
        let scratch_i32_ptr = next_local;
        extra_locals.push(ValType::I32);
        next_local += 1;
        let scratch_i32_end = next_local;
        extra_locals.push(ValType::I32);
        next_local += 1;

        Self {
            func,
            ctx,
            locals,
            extra_locals,
            next_local,
            scratch_i64_a,
            scratch_i32_ptr,
            scratch_i32_end,
            block_depth: 0,
            scope_depth: 0,
            loop_stack: Vec::new(),
        }
    }

    pub(crate) fn alloc_local(&mut self, name: &str, ty: Type) -> Option<u32> {
        let vt = val_type(&ty)?;
        if self.scope_depth == 0
            && let Some((idx, existing_ty)) = self.locals.get(name)
            && *existing_ty == ty
        {
            return Some(*idx);
        }
        let idx = self.next_local;
        self.next_local += 1;
        self.extra_locals.push(vt);
        self.locals.insert(name.to_owned(), (idx, ty));
        Some(idx)
    }

    pub(crate) fn alloc_temp_local(&mut self, vt: ValType) -> u32 {
        let idx = self.next_local;
        self.next_local += 1;
        self.extra_locals.push(vt);
        idx
    }

    pub(crate) fn infer_expr_type(&self, expr: &Expr) -> Result<Type, EmitError> {
        infer_expr_type(expr, &self.locals, self.ctx, &self.func.name)
    }

    pub(crate) fn emit_stmts(
        &mut self,
        stmts: &[Stmt],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        for stmt in stmts {
            self.emit_stmt(stmt, out)?;
        }
        Ok(())
    }

    fn emit_stmt(&mut self, stmt: &Stmt, out: &mut Vec<Ins<'static>>) -> Result<(), EmitError> {
        match stmt {
            Stmt::Let { name, value, .. } | Stmt::LetMut { name, value, .. } => {
                let ty = self.infer_expr_type(value)?;
                self.emit_expr(value, out)?;
                if let Some(idx) = self.alloc_local(name, ty) {
                    out.push(Ins::LocalSet(idx));
                }
            }
            Stmt::Set { name, value, .. } => {
                self.emit_expr(value, out)?;
                let Some((idx, ty)) = self.locals.get(name) else {
                    return Err(EmitError::UnknownSymbol {
                        function: self.func.name.clone(),
                        name: name.clone(),
                    });
                };
                let (idx, has_val) = (*idx, val_type(ty).is_some());
                if has_val {
                    out.push(Ins::LocalSet(idx));
                }
            }
            Stmt::Store { .. } | Stmt::StoreU8 { .. } | Stmt::CopyBytes { .. } => {
                self.emit_mem_stmt(stmt, out)?;
            }
            Stmt::SetField {
                target,
                field,
                value,
                ..
            } => self.emit_set_field(target, field, value, out)?,
            Stmt::If {
                cond,
                then_branch,
                else_branch,
                ..
            } => self.emit_if(cond, then_branch, else_branch, out)?,
            Stmt::Match {
                scrutinee, arms, ..
            } => self.emit_match(scrutinee, arms, out)?,
            Stmt::While { cond, body, .. } => self.emit_while(cond, body, out)?,
            Stmt::Scope { body, .. } => self.emit_scope(body, out)?,
            Stmt::Join {
                lhs_name,
                lhs_expr,
                rhs_name,
                rhs_expr,
                ..
            } => self.emit_join(lhs_name, lhs_expr, rhs_name, rhs_expr, out)?,
            Stmt::Break { .. } => {
                if let Some(&loop_depth) = self.loop_stack.last() {
                    let cont_rel = self.block_depth - 1 - loop_depth;
                    out.push(Ins::Br(cont_rel + 1));
                }
            }
            Stmt::Continue { .. } => {
                if let Some(&loop_depth) = self.loop_stack.last() {
                    let cont_rel = self.block_depth - 1 - loop_depth;
                    out.push(Ins::Br(cont_rel));
                }
            }
            Stmt::Assert { .. } => {}
            Stmt::Expr { expr, .. } => {
                let ty = self.infer_expr_type(expr)?;
                self.emit_expr(expr, out)?;
                if val_type(&ty).is_some() {
                    out.push(Ins::Drop);
                }
            }
            Stmt::Ret { value, .. } => {
                self.emit_expr(value, out)?;
                out.push(Ins::Return);
            }
        }
        Ok(())
    }

    fn emit_mem_stmt(&mut self, stmt: &Stmt, out: &mut Vec<Ins<'static>>) -> Result<(), EmitError> {
        match stmt {
            Stmt::Store {
                buf, index, value, ..
            } => {
                self.emit_buf_addr(buf, index, 8, out)?;
                self.emit_expr(value, out)?;
                out.push(Ins::I64Store(mem0(3, 0)));
            }
            Stmt::StoreU8 {
                buf, index, value, ..
            } => {
                self.emit_buf_addr(buf, index, 1, out)?;
                self.emit_expr(value, out)?;
                out.push(Ins::I64Store8(mem0(0, 0)));
            }
            Stmt::CopyBytes {
                dst,
                dst_off,
                src,
                src_off,
                count,
                ..
            } => {
                self.emit_buf_addr(dst, dst_off, 1, out)?;
                self.emit_buf_addr(src, src_off, 1, out)?;
                self.emit_expr(count, out)?;
                out.push(Ins::I32WrapI64);
                out.push(Ins::MemoryCopy {
                    src_mem: 0,
                    dst_mem: 0,
                });
            }
            _ => {}
        }
        Ok(())
    }

    fn emit_if(
        &mut self,
        cond: &Expr,
        then_branch: &[Stmt],
        else_branch: &[Stmt],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        self.emit_expr(cond, out)?;
        out.push(Ins::If(BlockType::Empty));
        self.block_depth += 1;
        self.emit_stmts(then_branch, out)?;
        if !else_branch.is_empty() {
            out.push(Ins::Else);
            self.emit_stmts(else_branch, out)?;
        }
        self.block_depth -= 1;
        out.push(Ins::End);
        Ok(())
    }

    fn emit_while(
        &mut self,
        cond: &Expr,
        body: &[Stmt],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        out.push(Ins::Block(BlockType::Empty));
        self.block_depth += 1;
        let loop_depth = self.block_depth;
        out.push(Ins::Loop(BlockType::Empty));
        self.block_depth += 1;
        self.loop_stack.push(loop_depth);

        self.emit_expr(cond, out)?;
        out.push(Ins::I32Eqz);
        out.push(Ins::BrIf(1));
        self.emit_stmts(body, out)?;
        out.push(Ins::Br(0));

        self.loop_stack.pop();
        self.block_depth -= 2;
        out.push(Ins::End);
        out.push(Ins::End);
        Ok(())
    }

    fn emit_buf_addr(
        &mut self,
        buf: &Expr,
        index: &Expr,
        stride: i32,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        self.emit_expr(buf, out)?;
        emit_unpack_ptr(out);
        self.emit_expr(index, out)?;
        out.push(Ins::I32WrapI64);
        if stride != 1 {
            out.push(Ins::I32Const(stride));
            out.push(Ins::I32Mul);
        }
        out.push(Ins::I32Add);
        Ok(())
    }

    pub(crate) fn emit_expr(
        &mut self,
        expr: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        match expr {
            Expr::Int(v) => out.push(Ins::I64Const(*v)),
            Expr::Int32(v) => out.push(Ins::I32Const(*v)),
            Expr::Float(v) => out.push(Ins::F64Const((*v).into())),
            Expr::Bool(b) => out.push(Ins::I32Const(i32::from(*b))),
            Expr::Unit => {}
            Expr::Str(s) => {
                let handle = self.ctx.string_handles.get(s).copied().unwrap_or(0);
                out.push(Ins::I64Const(handle));
            }
            Expr::Var(name) => self.emit_var(name, out)?,
            Expr::Hole(hole) => {
                return Err(EmitError::UnresolvedHole {
                    function: self.func.name.clone(),
                    hole: hole.clone(),
                });
            }
            Expr::Unary { op, arg } => self.emit_unary(*op, arg, out)?,
            Expr::Binary { op, lhs, rhs } => self.emit_binary(*op, lhs, rhs, out)?,
            Expr::Select {
                cond,
                then_val,
                else_val,
            } => {
                self.emit_expr(then_val, out)?;
                self.emit_expr(else_val, out)?;
                self.emit_expr(cond, out)?;
                out.push(Ins::Select);
            }
            Expr::Call { callee, args } => {
                for a in args {
                    self.emit_expr(a, out)?;
                }
                let &idx =
                    self.ctx
                        .fn_indices
                        .get(callee)
                        .ok_or_else(|| EmitError::UnknownSymbol {
                            function: self.func.name.clone(),
                            name: callee.clone(),
                        })?;
                out.push(Ins::Call(idx));
            }
            Expr::Host { op, args } => {
                for a in args {
                    self.emit_expr(a, out)?;
                }
                let idx = self.ctx.host_indices[op];
                out.push(Ins::Call(idx));
            }
            Expr::Alloc { count } => self.emit_alloc(count, 8, out)?,
            Expr::AllocBytes { count } => self.emit_alloc(count, 1, out)?,
            Expr::Load { buf, index } => {
                self.emit_buf_addr(buf, index, 8, out)?;
                out.push(Ins::I64Load(mem0(3, 0)));
            }
            Expr::LoadU8 { buf, index } => {
                self.emit_buf_addr(buf, index, 1, out)?;
                out.push(Ins::I64Load8U(mem0(0, 0)));
            }
            Expr::BufLen { buf } => {
                self.emit_expr(buf, out)?;
                out.push(Ins::I64Const(0xFFFF_FFFF));
                out.push(Ins::I64And);
            }
            Expr::NewStruct { name, args } => self.emit_new_struct(name, args, out)?,
            Expr::GetField { target, field } => self.emit_get_field(target, field, out)?,
            Expr::MakeEnum {
                enum_name,
                variant,
                args,
            } => self.emit_make_enum(enum_name, variant, args, out)?,
            Expr::IsVariant { target, variant } => self.emit_is_variant(target, variant, out)?,
            Expr::EnumTag { target } => {
                let _ = self.emit_enum_tag(target, out)?;
            }
            Expr::Race { lhs, rhs } => self.emit_race(lhs, rhs, out)?,
        }
        Ok(())
    }

    fn emit_var(&self, name: &str, out: &mut Vec<Ins<'static>>) -> Result<(), EmitError> {
        if let Some((idx, ty)) = self.locals.get(name) {
            if val_type(ty).is_some() {
                out.push(Ins::LocalGet(*idx));
            }
        } else if let Some(cval) = self.ctx.consts.get(name) {
            match cval {
                ConstVal::I64(v) => out.push(Ins::I64Const(*v)),
                ConstVal::I32(v) => out.push(Ins::I32Const(*v)),
                ConstVal::F64(v) => out.push(Ins::F64Const((*v).into())),
                ConstVal::Bool(b) => out.push(Ins::I32Const(i32::from(*b))),
                ConstVal::Bytes(s) => {
                    let handle = self.ctx.string_handles.get(s).copied().unwrap_or(0);
                    out.push(Ins::I64Const(handle));
                }
            }
        } else {
            return Err(EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: name.to_owned(),
            });
        }
        Ok(())
    }

    fn emit_alloc(
        &mut self,
        count: &Expr,
        elem_size: i32,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        self.emit_expr(count, out)?;
        out.push(Ins::LocalSet(self.scratch_i64_a));
        emit_bump_alloc_with_grow(
            self.scratch_i64_a,
            self.scratch_i32_ptr,
            self.scratch_i32_end,
            elem_size,
            out,
        );
        Ok(())
    }

    fn emit_unary(
        &mut self,
        op: UnOp,
        arg: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let ty = self.infer_expr_type(arg)?;
        match op {
            UnOp::Not => {
                self.emit_expr(arg, out)?;
                out.push(Ins::I32Eqz);
            }
            UnOp::Neg => match ty {
                Type::I32 => {
                    out.push(Ins::I32Const(0));
                    self.emit_expr(arg, out)?;
                    out.push(Ins::I32Sub);
                }
                Type::I64 => {
                    out.push(Ins::I64Const(0));
                    self.emit_expr(arg, out)?;
                    out.push(Ins::I64Sub);
                }
                Type::F64 => {
                    self.emit_expr(arg, out)?;
                    out.push(Ins::F64Neg);
                }
                _ => {}
            },
        }
        Ok(())
    }

    fn emit_binary(
        &mut self,
        op: BinOp,
        lhs: &Expr,
        rhs: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let ty = self.infer_expr_type(lhs)?;
        if op == BinOp::Implies {
            self.emit_expr(lhs, out)?;
            out.push(Ins::I32Eqz);
            self.emit_expr(rhs, out)?;
            out.push(Ins::I32Or);
            return Ok(());
        }

        self.emit_expr(lhs, out)?;
        self.emit_expr(rhs, out)?;
        out.push(binary_wasm_ins(&ty, op));
        Ok(())
    }
}
