//! WebAssembly lowering for tagged `enum` construction (`make`), tag tests (`is`, `tag`),
//! and exhaustive `match` dispatch.

use crate::emit::{EmitError, val_type};
use crate::fn_emit::FnEmitter;
use crate::mem_emit::{
    emit_bump_alloc_with_grow, emit_field_load, emit_field_store, emit_unpack_ptr,
    lookup_struct_field, mem0,
};
use terrane_ir::{EnumDef, Expr, MatchArm, MatchPattern, Type};
use wasm_encoder::{BlockType, Instruction as Ins, ValType};

impl FnEmitter<'_> {
    pub(crate) fn emit_make_enum(
        &mut self,
        enum_name: &str,
        variant: &str,
        args: &[Expr],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let en =
            self.ctx
                .enums
                .get(enum_name)
                .cloned()
                .ok_or_else(|| EmitError::UnknownSymbol {
                    function: self.func.name.clone(),
                    name: enum_name.to_owned(),
                })?;
        let (tag_idx, vdef) =
            en.variant_index(variant)
                .ok_or_else(|| EmitError::UnknownSymbol {
                    function: self.func.name.clone(),
                    name: format!("{enum_name}::{variant}"),
                })?;
        let tag_i64 = i64::try_from(tag_idx).unwrap_or(0);

        if !en.has_payload() {
            out.push(Ins::I64Const(tag_i64));
            return Ok(());
        }

        let slots = i64::try_from(en.slot_count()).unwrap_or(1);
        out.push(Ins::I64Const(slots));
        out.push(Ins::LocalSet(self.scratch_i64_a));
        emit_bump_alloc_with_grow(
            self.scratch_i64_a,
            self.scratch_i32_ptr,
            self.scratch_i32_end,
            8,
            out,
        );
        let handle_local = self.alloc_temp_local(ValType::I64);
        out.push(Ins::LocalSet(handle_local));

        // Slot 0: i64 discriminant tag.
        out.push(Ins::LocalGet(handle_local));
        emit_unpack_ptr(out);
        out.push(Ins::I64Const(tag_i64));
        out.push(Ins::I64Store(mem0(3, 0)));

        // Slots 1..=arity: payload fields in 8-byte aligned slots.
        for (i, (arg, fty)) in args.iter().zip(vdef.fields.iter()).enumerate() {
            out.push(Ins::LocalGet(handle_local));
            emit_unpack_ptr(out);
            self.emit_expr(arg, out)?;
            let offset = (u64::try_from(i).unwrap_or(0) + 1) * 8;
            emit_field_store(fty, offset, out);
        }
        out.push(Ins::LocalGet(handle_local));
        Ok(())
    }

    pub(crate) fn emit_enum_tag(
        &mut self,
        target: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<EnumDef, EmitError> {
        let Type::Named(ename) = self.infer_expr_type(target)? else {
            return Err(EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: "enum".to_owned(),
            });
        };
        let en = self
            .ctx
            .enums
            .get(&ename)
            .cloned()
            .ok_or_else(|| EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: ename,
            })?;
        self.emit_expr(target, out)?;
        if en.has_payload() {
            emit_unpack_ptr(out);
            out.push(Ins::I64Load(mem0(3, 0)));
        }
        Ok(en)
    }

    pub(crate) fn emit_is_variant(
        &mut self,
        target: &Expr,
        variant: &str,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let en = self.emit_enum_tag(target, out)?;
        let (tag_idx, _) = en
            .variant_index(variant)
            .ok_or_else(|| EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: format!("{}::{variant}", en.name),
            })?;
        out.push(Ins::I64Const(i64::try_from(tag_idx).unwrap_or(0)));
        out.push(Ins::I64Eq);
        Ok(())
    }

    pub(crate) fn emit_match(
        &mut self,
        scrutinee: &Expr,
        arms: &[MatchArm],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let Type::Named(ename) = self.infer_expr_type(scrutinee)? else {
            return Err(EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: "match_enum".to_owned(),
            });
        };
        let en = self
            .ctx
            .enums
            .get(&ename)
            .cloned()
            .ok_or_else(|| EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: ename,
            })?;

        let scrut_local = self.alloc_temp_local(ValType::I64);
        self.emit_expr(scrutinee, out)?;
        out.push(Ins::LocalSet(scrut_local));

        let tag_local = if en.has_payload() {
            let tl = self.alloc_temp_local(ValType::I64);
            out.push(Ins::LocalGet(scrut_local));
            emit_unpack_ptr(out);
            out.push(Ins::I64Load(mem0(3, 0)));
            out.push(Ins::LocalSet(tl));
            tl
        } else {
            scrut_local
        };

        self.emit_match_arms(scrut_local, tag_local, &en, arms, out)
    }

    fn emit_match_arms(
        &mut self,
        scrut_local: u32,
        tag_local: u32,
        en: &EnumDef,
        arms: &[MatchArm],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let Some((first, rest)) = arms.split_first() else {
            return Ok(());
        };
        if rest.is_empty() || matches!(first.pattern, MatchPattern::Wildcard) {
            return self.emit_match_arm_body(scrut_local, en, first, out);
        }

        let MatchPattern::Variant { variant, .. } = &first.pattern else {
            return self.emit_match_arm_body(scrut_local, en, first, out);
        };
        let (tag_idx, _) = en
            .variant_index(variant)
            .ok_or_else(|| EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: format!("{}::{variant}", en.name),
            })?;

        out.push(Ins::LocalGet(tag_local));
        out.push(Ins::I64Const(i64::try_from(tag_idx).unwrap_or(0)));
        out.push(Ins::I64Eq);
        out.push(Ins::If(BlockType::Empty));
        self.block_depth += 1;
        self.emit_match_arm_body(scrut_local, en, first, out)?;
        out.push(Ins::Else);
        self.emit_match_arms(scrut_local, tag_local, en, rest, out)?;
        self.block_depth -= 1;
        out.push(Ins::End);
        Ok(())
    }

    fn emit_match_arm_body(
        &mut self,
        scrut_local: u32,
        en: &EnumDef,
        arm: &MatchArm,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let saved_locals = self.locals.clone();
        if let MatchPattern::Variant { variant, bindings } = &arm.pattern
            && let Some((_, vdef)) = en.variant_index(variant)
        {
            for (idx, (bname, fty)) in bindings.iter().zip(vdef.fields.iter()).enumerate() {
                if bname == "_" {
                    continue;
                }
                if let Some(vt) = val_type(fty) {
                    let loc = self.alloc_temp_local(vt);
                    out.push(Ins::LocalGet(scrut_local));
                    emit_unpack_ptr(out);
                    let offset = (u64::try_from(idx).unwrap_or(0) + 1) * 8;
                    emit_field_load(fty, offset, out);
                    out.push(Ins::LocalSet(loc));
                    self.locals.insert(bname.clone(), (loc, fty.clone()));
                }
            }
        }
        let res = self.emit_stmts(&arm.body, out);
        self.locals = saved_locals;
        res
    }

    pub(crate) fn emit_set_field(
        &mut self,
        target: &Expr,
        field: &str,
        value: &Expr,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let Type::Named(sname) = self.infer_expr_type(target)? else {
            return Err(EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: field.to_owned(),
            });
        };
        let (offset, fty) = lookup_struct_field(self.ctx, &self.func.name, &sname, field)?;
        self.emit_expr(target, out)?;
        emit_unpack_ptr(out);
        self.emit_expr(value, out)?;
        emit_field_store(&fty, offset, out);
        Ok(())
    }

    pub(crate) fn emit_new_struct(
        &mut self,
        name: &str,
        args: &[Expr],
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let fields =
            self.ctx
                .structs
                .get(name)
                .cloned()
                .ok_or_else(|| EmitError::UnknownSymbol {
                    function: self.func.name.clone(),
                    name: name.to_owned(),
                })?;
        let field_count = i64::try_from(fields.len()).unwrap_or(0);
        out.push(Ins::I64Const(field_count));
        out.push(Ins::LocalSet(self.scratch_i64_a));
        emit_bump_alloc_with_grow(
            self.scratch_i64_a,
            self.scratch_i32_ptr,
            self.scratch_i32_end,
            8,
            out,
        );
        let handle_local = self.alloc_temp_local(ValType::I64);
        out.push(Ins::LocalSet(handle_local));
        for (i, (arg, (_, fty))) in args.iter().zip(fields.iter()).enumerate() {
            out.push(Ins::LocalGet(handle_local));
            emit_unpack_ptr(out);
            self.emit_expr(arg, out)?;
            emit_field_store(fty, u64::try_from(i).unwrap_or(0) * 8, out);
        }
        out.push(Ins::LocalGet(handle_local));
        Ok(())
    }

    pub(crate) fn emit_get_field(
        &mut self,
        target: &Expr,
        field: &str,
        out: &mut Vec<Ins<'static>>,
    ) -> Result<(), EmitError> {
        let Type::Named(sname) = self.infer_expr_type(target)? else {
            return Err(EmitError::UnknownSymbol {
                function: self.func.name.clone(),
                name: field.to_owned(),
            });
        };
        let (offset, fty) = lookup_struct_field(self.ctx, &self.func.name, &sname, field)?;
        self.emit_expr(target, out)?;
        emit_unpack_ptr(out);
        emit_field_load(&fty, offset, out);
        Ok(())
    }
}
