//! Per-function Wasm instruction lowering (structured control flow, arithmetic, linear-memory arenas).

use crate::emit::{EmitError, ModuleEmitCtx, val_type};
use std::collections::BTreeMap;
use terrane_ir::{BinOp, Expr, Function, Stmt, Type, UnOp};
use wasm_encoder::{
    BlockType, Function as WasmFn, Instruction as Ins, MemArg, MemArgTarget, ValType,
};

pub(crate) fn emit_function(func: &Function, ctx: &ModuleEmitCtx) -> Result<WasmFn, EmitError> {
    let mut emitter = FnEmitter::new(func, ctx);
    let mut instructions = Vec::new();
    emitter.emit_stmts(&func.body, &mut instructions)?;

    if !matches!(instructions.last(), Some(Ins::Return | Ins::Unreachable))
        && val_type(func.ret).is_some()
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

struct FnEmitter<'a> {
    func: &'a Function,
    ctx: &'a ModuleEmitCtx,
    locals: BTreeMap<String, (u32, Type)>,
    extra_locals: Vec<ValType>,
    next_local: u32,
    scratch_i64_a: u32,
    scratch_i32_ptr: u32,
}

impl<'a> FnEmitter<'a> {
    fn new(func: &'a Function, ctx: &'a ModuleEmitCtx) -> Self {
        let mut locals = BTreeMap::new();
        let mut next_local = 0u32;
        for p in &func.params {
            if val_type(p.ty).is_some() {
                locals.insert(p.name.clone(), (next_local, p.ty));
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

        Self {
            func,
            ctx,
            locals,
            extra_locals,
            next_local,
            scratch_i64_a,
            scratch_i32_ptr,
        }
    }

    fn alloc_local(&mut self, name: &str, ty: Type) -> Option<u32> {
        let vt = val_type(ty)?;
        if let Some(&(idx, existing_ty)) = self.locals.get(name)
            && existing_ty == ty
        {
            return Some(idx);
        }
        let idx = self.next_local;
        self.next_local += 1;
        self.extra_locals.push(vt);
        self.locals.insert(name.to_owned(), (idx, ty));
        Some(idx)
    }

    fn infer_expr_type(&self, expr: &Expr) -> Result<Type, EmitError> {
        match expr {
            Expr::Int(_) | Expr::Load { .. } | Expr::BufLen { .. } => Ok(Type::I64),
            Expr::Int32(_) => Ok(Type::I32),
            Expr::Float(_) => Ok(Type::F64),
            Expr::Bool(_) => Ok(Type::Bool),
            Expr::Unit => Ok(Type::Unit),
            Expr::Alloc { .. } => Ok(Type::Buf),
            Expr::Var(name) => {
                self.locals
                    .get(name)
                    .map(|&(_, ty)| ty)
                    .ok_or_else(|| EmitError::UnknownSymbol {
                        function: self.func.name.clone(),
                        name: name.clone(),
                    })
            }
            Expr::Hole(hole) => Err(EmitError::UnresolvedHole {
                function: self.func.name.clone(),
                hole: hole.clone(),
            }),
            Expr::Unary { op, arg } => match op {
                UnOp::Not => Ok(Type::Bool),
                UnOp::Neg => self.infer_expr_type(arg),
            },
            Expr::Binary { op, lhs, .. } => {
                if op.is_comparison() || op.is_logical() {
                    Ok(Type::Bool)
                } else {
                    self.infer_expr_type(lhs)
                }
            }
            Expr::Select { then_val, .. } => self.infer_expr_type(then_val),
            Expr::Call { callee, .. } => {
                self.ctx
                    .fn_types
                    .get(callee)
                    .copied()
                    .ok_or_else(|| EmitError::UnknownSymbol {
                        function: self.func.name.clone(),
                        name: callee.clone(),
                    })
            }
            Expr::Host { op, .. } => Ok(op.return_type()),
        }
    }

    fn emit_stmts(&mut self, stmts: &[Stmt], out: &mut Vec<Ins<'static>>) -> Result<(), EmitError> {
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
                let Some(&(idx, ty)) = self.locals.get(name) else {
                    return Err(EmitError::UnknownSymbol {
                        function: self.func.name.clone(),
                        name: name.clone(),
                    });
                };
                if val_type(ty).is_some() {
                    out.push(Ins::LocalSet(idx));
                }
            }
            Stmt::Store {
                buf, index, value, ..
            } => {
                self.emit_buf_addr(buf, index, out)?;
                self.emit_expr(value, out)?;
                out.push(Ins::I64Store(MemArg {
                    offset: 0,
                    align: 3,
                    target: MemArgTarget::Memory(0),
                    ordering: None,
                }));
            }
            Stmt::If {
                cond,
                then_branch,
                else_branch,
                ..
            } => {
                self.emit_expr(cond, out)?;
                out.push(Ins::If(BlockType::Empty));
                self.emit_stmts(then_branch, out)?;
                if !else_branch.is_empty() {
                    out.push(Ins::Else);
                    self.emit_stmts(else_branch, out)?;
                }
                out.push(Ins::End);
            }
            Stmt::While { cond, body, .. } => {
                out.push(Ins::Block(BlockType::Empty));
                out.push(Ins::Loop(BlockType::Empty));
                self.emit_expr(cond, out)?;
                out.push(Ins::I32Eqz);
                out.push(Ins::BrIf(1));
                self.emit_stmts(body, out)?;
                out.push(Ins::Br(0));
                out.push(Ins::End);
                out.push(Ins::End);
            }
            Stmt::Assert { .. } => {}
            Stmt::Expr { expr, .. } => {
                let ty = self.infer_expr_type(expr)?;
                self.emit_expr(expr, out)?;
                if val_type(ty).is_some() {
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

    fn emit_buf_addr(
        &mut self,
        buf: &Expr,
        index: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        self.emit_expr(buf, out)?;
        out.push(Ins::I64Const(32));
        out.push(Ins::I64ShrU);
        out.push(Ins::I32WrapI64);
        self.emit_expr(index, out)?;
        out.push(Ins::I32WrapI64);
        out.push(Ins::I32Const(8));
        out.push(Ins::I32Mul);
        out.push(Ins::I32Add);
        Ok(())
    }

    fn emit_expr(&mut self, expr: &Expr, out: &mut Vec<Ins<'static>>) -> Result<(), EmitError> {
        match expr {
            Expr::Int(v) => out.push(Ins::I64Const(*v)),
            Expr::Int32(v) => out.push(Ins::I32Const(*v)),
            Expr::Float(v) => out.push(Ins::F64Const((*v).into())),
            Expr::Bool(b) => out.push(Ins::I32Const(i32::from(*b))),
            Expr::Unit => {}
            Expr::Var(name) => {
                let Some(&(idx, ty)) = self.locals.get(name) else {
                    return Err(EmitError::UnknownSymbol {
                        function: self.func.name.clone(),
                        name: name.clone(),
                    });
                };
                if val_type(ty).is_some() {
                    out.push(Ins::LocalGet(idx));
                }
            }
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
            Expr::Alloc { count } => self.emit_alloc(count, out)?,
            Expr::Load { buf, index } => {
                self.emit_buf_addr(buf, index, out)?;
                out.push(Ins::I64Load(MemArg {
                    offset: 0,
                    align: 3,
                    target: MemArgTarget::Memory(0),
                    ordering: None,
                }));
            }
            Expr::BufLen { buf } => {
                self.emit_expr(buf, out)?;
                out.push(Ins::I64Const(0xFFFF_FFFF));
                out.push(Ins::I64And);
            }
        }
        Ok(())
    }

    fn emit_alloc(&mut self, count: &Expr, out: &mut Vec<Ins<'static>>) -> Result<(), EmitError> {
        self.emit_expr(count, out)?;
        out.push(Ins::LocalSet(self.scratch_i64_a));
        out.push(Ins::GlobalGet(0));
        out.push(Ins::LocalTee(self.scratch_i32_ptr));
        out.push(Ins::LocalGet(self.scratch_i64_a));
        out.push(Ins::I32WrapI64);
        out.push(Ins::I32Const(8));
        out.push(Ins::I32Mul);
        out.push(Ins::I32Add);
        out.push(Ins::GlobalSet(0));
        out.push(Ins::LocalGet(self.scratch_i32_ptr));
        out.push(Ins::I64ExtendI32U);
        out.push(Ins::I64Const(32));
        out.push(Ins::I64Shl);
        out.push(Ins::LocalGet(self.scratch_i64_a));
        out.push(Ins::I64Const(0xFFFF_FFFF));
        out.push(Ins::I64And);
        out.push(Ins::I64Or);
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
        out.push(binary_wasm_ins(ty, op));
        Ok(())
    }
}

const fn binary_wasm_ins(ty: Type, op: BinOp) -> Ins<'static> {
    match (ty, op) {
        (Type::I32 | Type::Bool, BinOp::Add) => Ins::I32Add,
        (Type::I32 | Type::Bool, BinOp::Sub) => Ins::I32Sub,
        (Type::I32 | Type::Bool, BinOp::Mul) => Ins::I32Mul,
        (Type::I32 | Type::Bool, BinOp::Div) => Ins::I32DivS,
        (Type::I32 | Type::Bool, BinOp::Rem) => Ins::I32RemS,
        (Type::I32 | Type::Bool, BinOp::Eq) => Ins::I32Eq,
        (Type::I32 | Type::Bool, BinOp::Ne) => Ins::I32Ne,
        (Type::I32 | Type::Bool, BinOp::Lt) => Ins::I32LtS,
        (Type::I32 | Type::Bool, BinOp::Le) => Ins::I32LeS,
        (Type::I32 | Type::Bool, BinOp::Gt) => Ins::I32GtS,
        (Type::I32 | Type::Bool, BinOp::Ge) => Ins::I32GeS,
        (Type::Bool, BinOp::And) => Ins::I32And,
        (Type::Bool, BinOp::Or) => Ins::I32Or,
        (Type::I64 | Type::Buf, BinOp::Add) => Ins::I64Add,
        (Type::I64 | Type::Buf, BinOp::Sub) => Ins::I64Sub,
        (Type::I64 | Type::Buf, BinOp::Mul) => Ins::I64Mul,
        (Type::I64 | Type::Buf, BinOp::Div) => Ins::I64DivS,
        (Type::I64 | Type::Buf, BinOp::Rem) => Ins::I64RemS,
        (Type::I64 | Type::Buf, BinOp::Eq) => Ins::I64Eq,
        (Type::I64 | Type::Buf, BinOp::Ne) => Ins::I64Ne,
        (Type::I64 | Type::Buf, BinOp::Lt) => Ins::I64LtS,
        (Type::I64 | Type::Buf, BinOp::Le) => Ins::I64LeS,
        (Type::I64 | Type::Buf, BinOp::Gt) => Ins::I64GtS,
        (Type::I64 | Type::Buf, BinOp::Ge) => Ins::I64GeS,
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
