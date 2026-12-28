//! Names with `::`, and what they are as values.

use crate::check::*;
use crate::coerce::Source;
use crate::emit::*;
use crate::solve::{Tri, What};
use common::code::*;
use common::code::Const;
use common::token::{Kind, Tok};
use common::types::{IntTy, Ty, TyKind, Tys};
use common::world::*;

#[derive(Clone, Debug)]
pub enum Path0 {
    /// Said before.
    Error,
    /// A name that means nothing, not said yet.
    Missing,
    Local(LocalId),
    /// Type arguments: those of the type, if it was written with a type; those behind the last name.
    Def(Def, PathArgs),
    /// A function of a type or trait, found by its name.
    Member { self_ty: Ty, of: Option<(TraitId, Tys)>, name: Tok, own: Vec<Ty> },
}
#[derive(Clone, Debug, Default)]
pub struct PathArgs { pub of_type: Option<Tys>, pub own: Vec<Ty> }

impl Check<'_, '_> {
    fn own_args_after(&mut self) -> Vec<Ty> {
        if self.peek() == Kind::PathSep && matches!(self.peek_at(1), Kind::Lt | Kind::Shl) { self.with_types(|p| p.generic_args(&[])) } else { Vec::new() }
    }

    pub fn read_path(&mut self) -> Path0 {
        let first = self.tok();
        let start = self.at;
        let self_ty = match first.kind {
            Kind::Lt | Kind::Shl => {
                self.next();
                let ty = self.read_ty();
                let of = if self.eat(Kind::As) {
                    let (of, args, _) = self.with_types(|p| p.trait_ref(Some(ty)));
                    let args = self.sol.ty.make_list(&args);
                    Some((of, args))
                } else { None };
                self.expect(Kind::Gt);
                self.expect(Kind::PathSep);
                let name = self.tok();
                self.next();
                if let Some((of, args)) = of && self.peek() == Kind::PathSep && self.peek_at(1) == Kind::Ident && let Some((assoc, None)) = self.world.assoc_named(of, name.sym) {
                    let ty = self.sol.norm(assoc, args);
                    self.flush();
                    ty
                } else {
                    let own = self.own_args_after();
                    return Path0::Member { self_ty: ty, of, name, own };
                }
            }
            Kind::SelfType => {
                self.next();
                let Some(ty) = self.world.self_ty(self.scope_id()) else {
                    self.error(411, start);
                    return Path0::Error;
                };
                let ty = self.sol.inst(ty, self.own_args);
                self.flush();
                if self.peek() != Kind::PathSep {
                    let TyKind::Adt(adt, args) = self.sol.ty.kind(ty) else { return Path0::Missing };
                    return Path0::Def(Def::Adt(adt), PathArgs { of_type: Some(args), own: Vec::new() });
                }
                ty
            }
            _ => {
                self.next();
                if self.peek() == Kind::PathSep && self.peek_at(1) == Kind::OpenParen {
                    // `Vec::()` is `Vec` with arguments as `Fn` has them.
                    self.jump(self.s.tape.close(self.at + 1) + 1);
                }
                let more = self.peek() == Kind::PathSep && self.peek_at(1) == Kind::Ident;
                if !more && !(self.peek() == Kind::PathSep && self.is_type_before_args(first)) {
                    let behind = if self.peek() == Kind::PathSep { self.s.tape.kind(self.s.tape.angle_end(self.at + 1)) } else { self.peek() };
                    let types = behind == Kind::OpenBrace && !self.no_struct;
                    if !types && let Some(local) = self.local_named(first) { return Path0::Local(local) }
                    let def = self.item_named(if types { Space::Types } else { Space::Values }, first.sym);
                    return match def {
                        Some(def) => {
                            let own = self.own_args_after();
                            Path0::Def(def, PathArgs { of_type: None, own })
                        }
                        None => {
                            self.own_args_after();
                            Path0::Missing
                        }
                    };
                }
                let mut def = self.item_named(Space::Types, first.sym);
                while let Some(Def::Module(module)) = def {
                    self.next();
                    let name = self.tok();
                    self.next();
                    let last = self.peek() != Kind::PathSep || self.peek_at(1) != Kind::Ident && !self.is_type_in(module, name);
                    let space = if last && (self.peek() != Kind::OpenBrace || self.no_struct) { Space::Values } else { Space::Types };
                    self.sol.ask(Question::Name(module, space, name.sym));
                    def = self.world.name_in(module, space, name.sym);
                    if last {
                        let Some(def) = def else {
                            self.error(425, self.at - 1);
                            return Path0::Error;
                        };
                        let own = self.own_args_after();
                        return Path0::Def(def, PathArgs { of_type: None, own });
                    }
                }
                match def {
                    Some(Def::Trait(of)) => {
                        let mut args = self.with_types(|p| p.generic_args(&[]));
                        let count = self.sol.trait_(of).generics.names.len();
                        args.insert(0, self.sol.ty.var());
                        while args.len() < count { args.push(self.sol.ty.var()) }
                        let (self_ty, args) = (args[0], self.sol.ty.make_list(&args));
                        self.expect(Kind::PathSep);
                        let name = self.tok();
                        self.next();
                        let own = self.own_args_after();
                        return Path0::Member { self_ty, of: Some((of, args)), name, own };
                    }
                    Some(Def::Adt(adt)) => {
                        let world = self.world;
                        let args = self.with_types(|p| {
                            let args = p.generic_args(&[])?;
                            p.fill_up(&world.adt(adt).generics, args, 0)
                        });
                        let mut args = args;
                        while args.len() < world.adt(adt).generics.names.len() { args.push(self.sol.ty.var()) }
                        let args = self.sol.ty.make_list(&args);
                        if self.peek() == Kind::PathSep && self.peek_at(1) == Kind::Ident {
                            let name = self.s.tape.tok(self.at + 1);
                            let item = self.sol.adt(adt);
                            if item.is_enum && let Some(variant) = item.variants.iter().position(|v| v.name == name.sym) {
                                self.next();
                                self.next();
                                let own = self.own_args_after();
                                let args = if own.is_empty() { args } else { self.sol.ty.make_list(&own) };
                                return Path0::Def(Def::Variant(adt, variant as u32), PathArgs { of_type: Some(args), own: Vec::new() });
                            }
                        }
                        self.sol.ty.make(TyKind::Adt(adt, args))
                    }
                    Some(Def::Param(n)) => {
                        let param = self.sol.ty.make(TyKind::Param(n));
                        // `T::Name::f()`
                        if self.peek_at(2) == Kind::PathSep && self.peek_at(3) == Kind::Ident {
                            self.jump(start);
                            let end = self.at + 3;
                            let toks = self.at..end;
                            let ty = self.assoc_path(toks);
                            self.jump(end);
                            ty
                        } else { param }
                    }
                    _ => {
                        let plain = self.sol.ty.plain;
                        match self.world.text(first.sym) {
                            "bool" => plain.bool,
                            "char" => plain.char,
                            "str" => plain.str,
                            name => match IntTy::from_name(name) {
                                Some(int) => self.sol.ty.int(int),
                                None => {
                                    self.error(433, start);
                                    while self.peek() == Kind::PathSep {
                                        self.next();
                                        self.own_args_after();
                                        self.next();
                                    }
                                    return Path0::Error;
                                }
                            },
                        }
                    }
                }
            }
        };
        self.expect(Kind::PathSep);
        let name = self.tok();
        self.next();
        if let TyKind::Adt(adt, args) = self.sol.ty.kind(self_ty) {
            let item = self.sol.adt(adt);
            if item.is_enum && let Some(variant) = item.variants.iter().position(|v| v.name == name.sym) {
                return Path0::Def(Def::Variant(adt, variant as u32), PathArgs { of_type: Some(args), own: Vec::new() });
            }
        }
        let own = self.own_args_after();
        Path0::Member { self_ty, of: None, name, own }
    }
    /// `T::Name`, as a type.
    fn assoc_path(&mut self, toks: std::ops::Range<u32>) -> Ty {
        let name = self.s.tape.tok(toks.end - 1);
        let param = self.s.tape.tok(toks.start);
        let Some(Def::Param(n)) = self.item_named(Space::Types, param.sym) else { return self.sol.ty.error() };
        let ty = self.sol.ty.make(TyKind::Param(n));
        for bound in self.sol.bounds {
            let Bound::Trait(of, args) = *bound else { continue };
            if self.sol.ty.item(args, 0) == ty && let Some((assoc, None)) = self.world.assoc_named(of, name.sym) {
                let ty = self.sol.norm(assoc, args);
                self.flush();
                return ty;
            }
        }
        self.error(220, toks.end - 1);
        self.sol.ty.error()
    }
    /// `Vec::<u8>::new`: the arguments are those of a type.
    fn is_type_before_args(&mut self, name: Tok) -> bool {
        let end = self.s.tape.angle_end(self.at + 1);
        self.s.tape.kind(end) == Kind::PathSep && matches!(self.item_named(Space::Types, name.sym), Some(Def::Adt(_) | Def::Trait(_)))
    }
    fn is_type_in(&mut self, module: ScopeId, name: Tok) -> bool {
        let end = self.s.tape.angle_end(self.at + 1);
        self.s.tape.kind(end) == Kind::PathSep && matches!(self.world.name_in(module, Space::Types, name.sym), Some(Def::Adt(_)))
    }

    /// The function that `Type::name` or `Trait::name` means, and the arguments known from that.
    pub fn member(&mut self, self_ty: Ty, of: Option<(TraitId, Tys)>, name: Tok, at: u32) -> Option<(FnId, Source, Option<Tys>)> {
        if let Some((of, args)) = of {
            let item = self.sol.trait_(of);
            let mut found = item.fns.iter().copied().find(|id| self.world.func(*id).name == name.sym).map(|id| (id, args));
            if found.is_none() {
                for bound in &item.supers {
                    let Bound::Trait(sup, tys) = *bound else { continue };
                    if let Some(id) = self.sol.trait_(sup).fns.iter().copied().find(|id| self.world.func(*id).name == name.sym) { found = Some((id, self.sol.inst_list(tys, args))) }
                }
            }
            let Some((id, args)) = found else {
                self.error(if self.s.tape.kind(at) == Kind::Gt || self.s.tape.kind(at.saturating_sub(2)) == Kind::Gt { 576 } else { 782 }, at);
                return None;
            };
            return Some((id, Source::Known(args), None));
        }
        let ty = self.settle_if_open(self_ty);
        let kind = self.sol.ty.kind(ty);
        if kind == TyKind::Error { return None }
        let Some(head) = self.world.head(kind) else {
            self.error(282, at);
            return None;
        };
        if head != Head::Param {
            self.sol.ask(Question::Inherent(head, name.sym));
            for &id in self.world.inherent(head, name.sym) {
                let Container::Impl(imp) = self.sol.func(id).container else { continue };
                let item = self.sol.impl_(imp);
                if !self.sol.ty.fits(item.self_ty, ty) { continue }
                let trial = self.sol.trial();
                let first = self.sol.s.fresh.len();
                let args = self.sol.method_args(id, Source::Impl);
                let own = self.sol.inst(item.self_ty, args);
                self.sol.need(&item.generics.bounds, args);
                let fits = self.sol.ty.unify(own, ty) && self.sol.eval(first) != Tri::No;
                self.sol.undo(trial);
                if fits { return Some((id, Source::Impl, Some(self.sol.ty.make_list(&[ty])))) }
            }
        } else {
            for bound in self.sol.bounds {
                let Bound::Trait(of, args) = *bound else { continue };
                if !self.sol.ty.try_unify(self.sol.ty.item(args, 0), ty) { continue }
                let item = self.sol.trait_(of);
                if let Some(id) = item.fns.iter().copied().find(|id| self.world.func(*id).name == name.sym) { return Some((id, Source::Known(args), None)) }
            }
        }
        let scope = self.scope_id();
        self.sol.ask(Question::TraitFns(scope, name.sym));
        let mut found = None;
        for &id in self.world.trait_fns(scope, name.sym) {
            let Container::Trait(of) = self.sol.func(id).container else { continue };
            let count = self.sol.trait_(of).generics.names.len();
            let mut args = vec![ty];
            while args.len() < count { args.push(self.sol.ty.var()) }
            let args = self.sol.ty.make_list(&args);
            if self.sol.holds(of, args) == Tri::No { continue }
            if found.is_some() {
                self.error(34, at);
                return None;
            }
            found = Some((id, Source::Known(args), None));
        }
        if found.is_none() { self.error(599, at) }
        found
    }

    fn is_plain_type(&self, sym: common::token::Symbol) -> bool {
        let name = self.world.text(sym);
        matches!(name, "bool" | "char" | "str") || IntTy::from_name(name).is_some()
    }

    /// All type arguments of a function: `of` tells those of its impl or trait, `own` was written.
    pub fn fn_args(&mut self, id: FnId, of: Source, self_ty: Option<Ty>, own: &[Ty], at: u32) -> Tys {
        let func = self.sol.func(id);
        let mut args = self.sol.method_args(id, of);
        let outer = match func.container { Container::None | Container::Constructor(..) => 0, _ => func.generics.outer };
        let open = func.generics.names.len() - outer - func.generics.unnamed;
        if !own.is_empty() {
            if own.len() == open {
                let mut all = self.sol.ty.list(args).to_vec();
                all[outer..outer + open].copy_from_slice(own);
                args = self.sol.ty.make_list(&all);
            } else { self.error(107, at) }
        }
        if let (Some(ty), Container::Impl(imp)) = (self_ty, func.container) {
            let own = self.sol.inst(self.world.impl_(imp).self_ty, args);
            self.sol.ty.unify(own, ty);
        }
        args
    }
    /// What the function's bounds say. The first of a trait's function is that of the trait itself: the callee wants its impl.
    pub fn need_fn(&mut self, id: FnId, args: Tys, callee: Option<u32>) {
        self.flush();
        let func = self.sol.func(id);
        self.sol.need(&func.generics.bounds, args);
        let trait_ = match func.container { Container::Trait(of) => Some(of), _ => None };
        let mut callee = callee;
        for what in std::mem::take(&mut self.sol.s.fresh) {
            let own = matches!(what, What::Trait(of, _) if Some(of) == trait_);
            let callee = if own { callee.take() } else { None };
            self.need(what, callee);
        }
    }

    /// The function that a path names, with its arguments. `None`: it is no function, or an error.
    pub fn path_fn(&mut self, path: &Path0, at: u32) -> Option<(FnId, Tys)> {
        match path {
            Path0::Def(Def::Fn(id), args) => Some((*id, self.fn_args(*id, Source::Trait, None, &args.own, at))),
            Path0::Def(Def::Adt(adt), _) if self.is_private(*adt) => {
                self.error(423, at);
                None
            }
            Path0::Def(Def::Adt(adt), args) => {
                let id = self.sol.adt(*adt).variants[0].constructor?;
                Some((id, args.of_type.unwrap_or_else(|| self.fn_args(id, Source::Trait, None, &args.own, at))))
            }
            Path0::Def(Def::Variant(adt, variant), args) => {
                let id = self.sol.adt(*adt).variants[*variant as usize].constructor?;
                Some((id, args.of_type.unwrap_or_else(|| self.fn_args(id, Source::Trait, None, &args.own, at))))
            }
            Path0::Member { self_ty, of, name, own } => {
                let (id, source, known) = self.member(*self_ty, *of, *name, at)?;
                let self_ty = known.map(|tys| self.sol.ty.item(tys, 0));
                Some((id, self.fn_args(id, source, self_ty, own, at)))
            }
            _ => None,
        }
    }

    /// The library's structs with `(..)` have fields that a case cannot name.
    pub fn is_private(&self, adt: AdtId) -> bool { adt == self.world.lang.box_ }

    /// What a path is as a value.
    pub fn path_val(&mut self, path: Path0, at: u32) -> Val {
        match &path {
            Path0::Error => return self.error_val(),
            Path0::Missing => {
                // Is it something else than a value?
                let sym = self.s.tape.tok(at).sym;
                let other = self.is_plain_type(sym) || self.item_named(Space::Macros, sym).is_some() || self.item_named(Space::Types, sym).is_some();
                self.error(if other { 423 } else { 425 }, at);
                return Val { place: true, ..self.error_val() };
            }
            Path0::Local(local) => return Val { place: true, ..self.local_val(*local) },
            Path0::Def(Def::Adt(adt), _) if self.is_private(*adt) => {
                self.error(423, at);
                return self.error_val();
            }
            Path0::Def(Def::Const(id), _) => {
                let ty = self.sol.const_(*id).ty;
                let op = self.constant(ty, Const::Item(*id));
                return self.val(ty, Is::Op(op));
            }
            Path0::Def(def @ (Def::Adt(_) | Def::Variant(..)), args) => {
                let (adt, variant) = match *def { Def::Variant(adt, n) => (adt, n), Def::Adt(adt) => (adt, 0), _ => unreachable!("one of both") };
                let item = self.sol.adt(adt);
                let shape = item.variants.get(variant as usize).map_or(Shape::Named, |v| v.shape);
                if shape == Shape::Unit && (!item.is_enum || matches!(def, Def::Variant(..))) {
                    let tys = match args.of_type {
                        Some(tys) => tys,
                        None if args.own.len() == item.generics.names.len() => self.sol.ty.make_list(&args.own),
                        None => self.sol.ty.var_list(item.generics.names.len()),
                    };
                    let ty = self.sol.ty.make(TyKind::Adt(adt, tys));
                    if self.sol.has_drop(adt) {
                        let inst = self.emit(Op::Make, 0, variant as u16, ty, 0, 0);
                        return self.value(ty, inst);
                    }
                    let op = self.constant(ty, if item.is_enum { Const::Tree { variant, parts: Vec::new() } } else { Const::Empty });
                    return self.val(ty, Is::Op(op));
                }
                if shape != Shape::Tuple {
                    self.error(if matches!(def, Def::Variant(..)) { 533 } else { 423 }, at);
                    return self.error_val();
                }
            }
            Path0::Def(Def::Fn(_), _) | Path0::Member { .. } => {}
            Path0::Def(..) => {
                self.error(423, at);
                return self.error_val();
            }
        }
        let Some((id, args)) = self.path_fn(&path, at) else { return self.error_val() };
        self.need_fn(id, args, None);
        let ty = self.sol.ty.make(TyKind::FnDef(id, args));
        let op = self.constant(ty, Const::Empty);
        self.val(ty, Is::Op(op))
    }
}
