//! Names with `::`, and what they are as values.

use crate::check::*;
use crate::code::open::Const;
use crate::code::*;
use crate::coerce::{Round, Source};
use crate::door::{Defaults, Door, Scopes};
use crate::emit::*;
use crate::items::*;
use crate::problem::Wrong;
use crate::solve::Tri;
use crate::token::{Kind, Symbol, Tok};
use crate::told::{PathPart, PathTo};
use crate::ty_parse::Takes;
use crate::types::{Ty, TyKind, Tys};
use crate::write::ListAt;
use derust_traits::term::Kind as TermKind;

/// Why a path means nothing, and the token of the name with which that begins.
#[derive(Clone, Copy, Debug)]
pub struct NoName {
    pub why: Wrong,
    pub at: u32,
}
impl Default for NoName {
    fn default() -> Self {
        NoName { why: Wrong::NoSuchName, at: 0 }
    }
}

#[derive(Clone, Debug)]
pub enum Path0 {
    /// Said before.
    Error,
    /// A name that means nothing, not said yet.
    Missing,
    Local(LocalId),
    Def(Def, PathArgs),
    /// An item of a type or trait, found by its name. `own`: where its type arguments stand, if there are any.
    Member {
        self_ty: Ty,
        of: Option<(TraitId, Tys)>,
        name: Tok,
        own: Option<u32>,
    },
}
/// Type arguments: those of the type, if it was written with a type; and where those behind the last name stand.
#[derive(Clone, Copy, Debug)]
pub struct PathArgs {
    pub of_type: Option<Tys>,
    pub own: Option<u32>,
    /// It is a variant that was looked up in a type, as in `Self::A` or `<T>::A`, and not by its own name.
    pub by_type: bool,
}

/// Where the next name of a path is looked for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Within {
    /// It is the first.
    Scope,
    /// The first, behind a `::`.
    Crates,
    Module(ModuleId),
}

/// The function or constant of this name that a trait declares.
fn item_named(of: &Trait, name: Symbol) -> Option<Member> {
    let function = of.fns.iter().find(|f| f.0 == name).map(|f| Member::Fn(f.1));
    function.or_else(|| of.consts.iter().find(|c| c.0 == name).map(|c| Member::Const(c.1)))
}

impl<W: Door> Check<'_, '_, W> {
    /// Passes over `::<..>`, whose parameters are known only when the name is.
    pub fn pass_args(&mut self) -> Option<u32> {
        if self.peek() != Kind::PathSep || !matches!(self.peek_at(1), Kind::Lt | Kind::Shl) {
            return None;
        }
        let at = self.at;
        self.jump(self.s.tape.angle_end(at + 1));
        Some(at)
    }
    /// Where the arguments end that a name before the cursor may have.
    fn behind_args(&self) -> u32 {
        if self.peek() == Kind::PathSep && matches!(self.peek_at(1), Kind::Lt | Kind::Shl) {
            self.s.tape.angle_end(self.at + 1)
        } else {
            self.at
        }
    }
    /// The end of the arguments, if the name before the cursor is a type with something in it, as in `T::Of::name` and
    /// `T::Of::<u8>::name`.
    fn type_goes_on(&self) -> Option<u32> {
        let end = self.behind_args();
        (self.s.tape.kind(end) == Kind::PathSep && self.s.tape.kind(end + 1) == Kind::Ident).then_some(end)
    }
    fn lookup(&mut self, within: Within, space: Space, name: Tok) -> Option<Def> {
        match within {
            Within::Scope => self.item_named(space, name),
            Within::Crates => {
                let scope = self.scope_id();
                self.sol.door.name_of_crate(scope, name.at, space, name.sym)
            }
            Within::Module(module) => {
                let from = self.s.tape.scope_of(name.mark);
                self.sol.door.within(from, module, space, name.sym)
            }
        }
    }

    #[cold]
    fn why_unnamed(&mut self, within: Within, space: Space, name: Tok) -> Wrong {
        match within {
            Within::Crates => Wrong::NoSuchName,
            Within::Scope => {
                let scope = self.scope_id();
                self.sol.door.why_unnamed(Some(scope), None, name, space)
            }
            Within::Module(module) => {
                let from = self.s.tape.scope_of(name.mark);
                self.sol.door.why_unnamed(from, Some(module), name, space)
            }
        }
    }
    /// Of a path that has come out as `Path0::Missing`, which begins at `start`.
    pub fn tell_unnamed(&mut self, start: u32) {
        let NoName { why, at } = self.s.unnamed;
        // What is there is another thing: that is the whole path.
        let is_other = matches!(why, Wrong::OnlyType | Wrong::OnlyValue);
        self.error(why, if is_other { start } else { at.max(start) })
    }
    /// The same where a struct or a pattern is asked for. `else_`: what it is if there is nothing of that name.
    pub fn error_of_unnamed(&mut self, else_: Wrong, start: u32) {
        let why = std::mem::take(&mut self.s.unnamed).why;
        let is_known = matches!(why, Wrong::AmbiguousName | Wrong::PrivateItem | Wrong::OuterGeneric);
        self.error(if is_known { why } else { else_ }, start)
    }
    /// Notes why `name`, at the token `at`, is no value.
    #[cold]
    pub fn note_unnamed(&mut self, name: Tok, at: u32) {
        let why = self.why_unnamed(Within::Scope, Space::Values, name);
        self.s.unnamed = NoName { why, at };
    }

    pub fn read_path(&mut self) -> Path0 {
        let start = self.at;
        self.s.path_types.clear();
        if matches!(self.peek(), Kind::Lt | Kind::Shl) {
            return self.qualified_path();
        }
        let mut within = if self.eat(Kind::PathSep) {
            Within::Crates
        } else {
            Within::Scope
        };
        loop {
            let tok = self.tok();
            self.next();
            let behind = if self.peek() == Kind::PathSep && matches!(self.peek_at(1), Kind::Lt | Kind::Shl) {
                self.s.tape.angle_end(self.at + 1)
            } else {
                self.at
            };
            let last = self.s.tape.kind(behind) != Kind::PathSep;
            let types = !last || self.s.tape.kind(behind) == Kind::OpenBrace && !self.no_struct;
            if last
                && !types
                && within == Within::Scope
                && let Some(local) = self.local_named(tok)
            {
                self.takes_no_args();
                return Path0::Local(local);
            }
            let mut def = self.lookup(within, if types { Space::Types } else { Space::Values }, tok);
            // A unit struct or variant before a block, or a name of a struct where a pattern stands.
            if def.is_none() && last {
                def = self.lookup(within, if types { Space::Values } else { Space::Types }, tok)
            }
            if def.is_none() {
                let space = if types { Space::Types } else { Space::Values };
                let why = self.why_unnamed(within, space, tok);
                self.s.unnamed = NoName { why, at: self.at - 1 };
            }
            if last {
                return self.last_of_path(def, start);
            }
            if within == Within::Scope
                && let Some(Def::Module(module)) = def
            {
                let behind = (self.peek_at(1) == Kind::Ident).then(|| self.s.tape.sym(self.at + 1));
                def = self
                    .sol
                    .plain_type(module, tok.sym, behind)
                    .map_or(def, |plain| Some(Def::Type(plain)));
            }
            let Some(Def::Module(module)) = def else {
                return self.path_within(def, start);
            };
            self.expect(Kind::PathSep);
            within = Within::Module(module);
        }
    }
    /// `<T as Trait<..>>::name`, `<T>::name`
    fn qualified_path(&mut self) -> Path0 {
        let end = self.s.tape.angle_end(self.at);
        let start = self.at;
        let (ty, of) = self.with_types_to(Some(end), |p| p.qualified());
        if self.tells_here()
            && let Some((ty, of)) = self.as_written(start, |p| p.qualified())
        {
            self.s.path_types.push((PathPart::SelfType, ty));
            let args = of.map_or(Vec::new(), |(_, args)| args);
            self.s
                .path_types
                .extend((0..).zip(args).skip(1).map(|(n, ty)| (PathPart::OfTrait(n), ty)))
        }
        self.expect(Kind::PathSep);
        let Some((of, args)) = of else {
            return self.path_after(ty);
        };
        let args = self.sol.ty.make_list(&args);
        let name = self.tok();
        self.next();
        if let Some(end) = self.type_goes_on() {
            let ty = self.with_types_to(Some(end), |p| {
                p.in_expr = true;
                let (assoc, pattern) = p.sol.door.assoc_named(of, name.sym).ok_or(Wrong::NoSuchAssocType)?;
                let goal = p.sol.plain_inst(pattern, args);
                let args = p.sol.ty.kids(goal);
                p.assoc_with(assoc, args)
            });
            self.expect(Kind::PathSep);
            return self.path_after(ty);
        }
        let own = self.pass_args();
        return Path0::Member { self_ty: ty, of: Some((of, args)), name, own };
    }
    /// What the last name of a path means, which begins at `start`.
    pub fn last_of_path(&mut self, def: Option<Def>, start: u32) -> Path0 {
        match def {
            Some(Def::Type(ty)) => {
                let ty = self.sol.normal(ty.erased);
                self.adt_def(ty)
            }
            Some(Def::SelfCtor(ty)) => {
                self.takes_no_args();
                self.adt_def(ty)
            }
            // An alias of a struct is no name of its constructor.
            Some(Def::Alias(_)) if self.s.tape.kind(self.behind_args()) != Kind::OpenBrace => {
                self.pass_args();
                self.s.unnamed = NoName { why: Wrong::NotAValue, at: start };
                Path0::Missing
            }
            Some(Def::Alias(_)) => {
                self.jump(start);
                let ty = self.with_types(|p| {
                    p.in_expr = true;
                    p.ty()
                });
                self.adt_def(ty)
            }
            Some(def) => {
                let own = self.pass_args();
                Path0::Def(def, PathArgs { of_type: None, own, by_type: false })
            }
            None => {
                self.pass_args();
                Path0::Missing
            }
        }
    }
    /// Arguments behind the last name are an error.
    fn takes_no_args(&mut self) {
        if let Some(own) = self.pass_args() {
            self.error(Wrong::ArgsNotAllowed, own + 2)
        }
    }
    /// Goes on behind a name that is no module: with an item of a type or trait.
    fn path_within(&mut self, def: Option<Def>, start: u32) -> Path0 {
        match def {
            Some(Def::Trait(of)) => {
                let generics = &self.sol.door.trait_(of).generics;
                let from = self.at;
                let written = self.with_types(|p| p.generic_args(generics, 1, Takes::OfTrait));
                self.tell_args(from, PathPart::OfTrait, generics, 1);
                let mut args = vec![self.sol.ty.var()];
                args.extend(written);
                while args.len() < generics.kinds.len() {
                    args.push(self.sol.ty.var_for(generics.kinds[args.len()]))
                }
                let (self_ty, args) = (args[0], self.sol.ty.make_list(&args));
                self.expect(Kind::PathSep);
                let name = self.tok();
                if item_named(self.sol.door.trait_(of), name.sym).is_none()
                    && self.sol.door.edition_at(self.s.tape.place(start)) < 2021
                {
                    // `Trait::f` is `<dyn Trait>::f`.
                    self.jump(start);
                    let ty = self.with_types(|p| p.ty());
                    self.expect(Kind::PathSep);
                    return self.path_after(ty);
                }
                self.next();
                let own = self.pass_args();
                return Path0::Member { self_ty, of: Some((of, args)), name, own };
            }
            Some(Def::Adt(adt)) => {
                let generics = &self.sol.door.adt(adt).generics;
                let args = self.with_types(|p| {
                    p.in_expr = true;
                    let args = p.generic_args(generics, 0, Takes::OfType)?;
                    p.fill_up(Defaults::Adt(adt), generics, args, 0)
                });
                let ty = self.sol.ty.mk(TermKind::Adt(adt), &args);
                self.expect(Kind::PathSep);
                return match self.path_behind(ty, true) {
                    Path0::Def(def, args) => Path0::Def(def, PathArgs { by_type: false, ..args }),
                    path => path,
                };
            }
            Some(Def::Alias(d)) => {
                let alias = self.sol.door.alias(d);
                let args = self.with_types(|p| {
                    p.in_expr = true;
                    let args = p.generic_args(&alias.generics, 0, Takes::OfType)?;
                    p.fill_up(Defaults::Alias(d), &alias.generics, args, 0)
                });
                let args = self.sol.ty.make_list(&args);
                let ty = self.sol.inst(alias.ty.erased, args);
                self.flush();
                self.expect(Kind::PathSep);
                return self.path_after(ty);
            }
            Some(Def::Type(ty)) => {
                let ty = self.sol.normal(ty.erased);
                self.flush();
                self.expect(Kind::PathSep);
                return self.path_after(ty);
            }
            Some(Def::Param(n)) => {
                let ty = self.sol.ty.mk(TermKind::Param(n), &[]);
                self.expect(Kind::PathSep);
                return self.path_after(ty);
            }
            _ => {
                match self.s.unnamed {
                    NoName { why: Wrong::NoSuchName, at } if def.is_none() => self.error(Wrong::NoSuchPath, at),
                    NoName { why, at } if def.is_none() => self.error(why, at),
                    _ => self.error(Wrong::NoSuchPath, start),
                }
                while self.eat(Kind::PathSep) {
                    if matches!(self.peek(), Kind::Lt | Kind::Shl) {
                        self.jump(self.s.tape.angle_end(self.at))
                    } else {
                        self.next()
                    }
                }
                return Path0::Error;
            }
        }
    }
    fn adt_def(&mut self, ty: Ty) -> Path0 {
        let ty = self.sol.ty.shallow(ty);
        let TyKind::Adt(adt, args) = self.sol.ty.kind(ty) else {
            // `Self` or an alias of something that is no struct.
            self.s.unnamed = NoName { why: Wrong::NotAValue, at: 0 };
            return Path0::Missing;
        };
        self.flush();
        Path0::Def(Def::Adt(adt), PathArgs { of_type: Some(args), own: None, by_type: false })
    }
    /// Behind `Type::`.
    fn path_after(&mut self, ty: Ty) -> Path0 {
        self.path_behind(ty, false)
    }
    /// `by_name`: the type is an enum or a struct that was named itself.
    fn path_behind(&mut self, mut ty: Ty, by_name: bool) -> Path0 {
        loop {
            let name = self.tok();
            self.next();
            if let TyKind::Adt(adt, args) = self.sol.ty.kind(ty) {
                let item = self.sol.adt(adt);
                if item.is_enum
                    && let Some(variant) = item.variants.iter().position(|v| v.name == name.sym)
                {
                    // Arguments behind the variant are those of the enum.
                    let own = self.pass_args();
                    // Of an alias they can't be.
                    if let Some(own) = own.filter(|_| !by_name) {
                        self.error(Wrong::ArgsNotAllowed, own + 2);
                    }
                    let args = own.map_or(args, |own| self.args_of_adt(own, adt));
                    return Path0::Def(
                        Def::Variant(adt, variant as u32),
                        PathArgs { of_type: Some(args), own: None, by_type: true },
                    );
                }
            }
            if let Some(end) = self.type_goes_on() {
                ty = self.with_types_to(Some(end), |p| {
                    p.in_expr = true;
                    p.assoc_of(ty, name.sym)?.ok_or(Wrong::NoSuchAssocType.into())
                });
                self.expect(Kind::PathSep);
                continue;
            }
            // `Self::Of { .. }`
            if self.s.tape.kind(self.behind_args()) == Kind::OpenBrace && !self.no_struct {
                let start = self.at;
                if let Some(ty) = self.with_types(|p| {
                    p.in_expr = true;
                    p.assoc_of(ty, name.sym)
                }) {
                    return self.adt_def(ty);
                }
                self.jump(start);
            }
            let own = self.pass_args();
            return Path0::Member { self_ty: ty, of: None, name, own };
        }
    }

    /// The arguments that stand at `own`, for the parameters from `from` on; what is left out is a variable.
    pub fn args_at(&mut self, own: u32, generics: &Generics, from: usize) -> Tys {
        self.args_or_defaults(own, generics, from, None)
    }
    /// The same for a type: if some are written, defaults tell the others.
    pub fn args_of_adt(&mut self, own: u32, adt: AdtId) -> Tys {
        let generics = &self.sol.adt(adt).generics;
        self.args_or_defaults(own, generics, 0, Some(Defaults::Adt(adt)))
    }
    fn args_or_defaults(&mut self, own: u32, generics: &Generics, from: usize, defaults: Option<Defaults>) -> Tys {
        let back = self.at;
        self.jump(own);
        let mut args = self.with_types(|p| {
            p.in_expr = true;
            let args = p.generic_args(generics, from, if defaults.is_some() { Takes::OfType } else { Takes::OfFn })?;
            match defaults {
                Some(of) => p.fill_up(of, generics, args, from),
                None => Ok(args),
            }
        });
        self.tell_args(own, PathPart::Own, generics, from);
        self.jump(back);
        // If there are too many, that was told.
        args.truncate(generics.kinds.len().saturating_sub(from));
        while from + args.len() < generics.kinds.len() {
            args.push(self.sol.ty.var_for(generics.kinds[from + args.len()]))
        }
        self.sol.ty.make_list(&args)
    }

    /// What `Type::name` or `Trait::name` means: the item, and the arguments known from that.
    pub fn member(
        &mut self,
        self_ty: Ty,
        of: Option<(TraitId, Tys)>,
        name: Tok,
        at: u32,
    ) -> Option<(Member, Source, Option<Ty>)> {
        if let Some((of, args)) = of {
            for (sup, pattern) in &self.sol.trait_(of).supers {
                let Some(found) = item_named(self.sol.door.trait_(*sup), name.sym) else {
                    continue;
                };
                let goal = self.sol.plain_inst(*pattern, args);
                let args = self.sol.ty.kids(goal);
                return Some((found, Source::Known(args), None));
            }
            self.error(Wrong::NotInTrait, at);
            return None;
        }
        let ty = self.settle_if_open(self_ty);
        if self.sol.ty.kind(ty) == TyKind::Error {
            return None;
        }
        let mut round = Round::START;
        let mut found = self.member_of(ty, name, &mut round);
        if matches!(found, Err(Wrong::NoSuchMember)) && round.next() {
            found = self.member_of(ty, name, &mut round)
        }
        match found {
            Ok(found) => {
                let place = self.place_of(at);
                self.sol.takes_item(found.0, place);
                Some(found)
            }
            Err(wrong) => {
                let is_private = wrong == Wrong::NoSuchMember && self.has_private_member(ty, name.sym);
                self.error(if is_private { Wrong::PrivateMember } else { wrong }, at);
                None
            }
        }
    }
    /// Has the type, or what it leads to by dereferences, an item of this name that can't be seen from here?
    #[cold]
    pub fn has_private_member(&mut self, ty: Ty, name: Symbol) -> bool {
        self.any_behind(ty, |this, ty| {
            let Some(head) = Head::of(&this.sol.ty.a.terms, ty) else { return false };
            this.sol.door.inherent(head, name).iter().any(|member| {
                let within = match *member {
                    Member::Fn(id) => this.sol.func(id).within,
                    Member::Const(id) => this.sol.const_(id).within,
                };
                !this.sol.door.is_visible(within)
            })
        })
    }
    /// The same of a field.
    #[cold]
    pub fn has_private_field(&mut self, ty: Ty, name: Symbol) -> bool {
        self.any_behind(ty, |this, ty| match this.sol.ty.kind(ty) {
            TyKind::Adt(adt, _) if !this.sol.adt(adt).is_enum => {
                this.sol.adt(adt).variants[0].fields.iter().any(|field| field.name == name)
            }
            _ => false,
        })
    }
    /// Does `is` hold for the type or for one that it leads to by dereferences?
    fn any_behind(&mut self, mut ty: Ty, mut is: impl FnMut(&mut Self, Ty) -> bool) -> bool {
        const MOST: usize = 32;
        for _ in 0..MOST {
            ty = self.sol.ty.shallow(ty);
            if is(self, ty) {
                return true;
            }
            let Some((next, _)) = self.sol.deref(ty) else { break };
            ty = next
        }
        self.sol.s.fresh.clear();
        false
    }
    fn member_of(&mut self, ty: Ty, name: Tok, round: &mut Round) -> Result<(Member, Source, Option<Ty>), Wrong> {
        // `<_>::default()`: only a trait in scope can have it.
        if self.sol.ty.is_open(ty) {
            return self.member_of_scope(ty, name, round);
        }
        if let Some(found) = self.inherent_member(ty, name, round) {
            return Ok((found, Source::Impl, Some(ty)));
        }
        // By one bound or object. Of several, `T: A<u8> + A<char>`, only the use tells which is meant.
        let mut by_bound: Option<(Member, Tys)> = None;
        // Only a parameter has the items of its bounds as its own: for `T::Item` their trait has to be in scope.
        let is_own = matches!(self.sol.ty.kind(ty), TyKind::Param(_));
        let scope = self.scopes_of(name);
        for (of, goal) in self.sol.bounds_on(ty) {
            if !is_own && !self.sol.door.is_in_scope(of, scope, name.sym) {
                continue;
            }
            let Some(found) = item_named(self.sol.door.trait_(of), name.sym) else {
                continue;
            };
            if self.sol.passes_over(found, round) {
                continue;
            }
            let args = self.sol.ty.kids(goal);
            match by_bound {
                None => by_bound = Some((found, args)),
                Some((before, one)) if before == found && self.sol.ty.list(one) != self.sol.ty.list(args) => {
                    let own = self.sol.ty.make_list(&[ty]);
                    by_bound = Some((found, own))
                }
                Some(_) => {}
            }
        }
        if by_bound.is_none() && matches!(self.sol.ty.kind(ty), TyKind::Dyn(..)) {
            for (id, args) in self.sol.dyn_members(ty, name.sym) {
                if self.sol.passes_over(Member::Fn(id), round) {
                    continue;
                }
                match by_bound {
                    None => by_bound = Some((Member::Fn(id), args)),
                    Some((before, _)) if before == Member::Fn(id) => {
                        let own = self.sol.ty.make_list(&[ty]);
                        by_bound = Some((before, own))
                    }
                    Some(_) => {}
                }
            }
        }
        if let Some((found, args)) = by_bound {
            return Ok((found, Source::Known(args), None));
        }
        self.member_of_scope(ty, name, round)
    }
    /// An item of an impl without a trait that fits the type.
    fn inherent_member(&mut self, ty: Ty, name: Tok, round: &mut Round) -> Option<Member> {
        if let Some(head) = Head::of(&self.sol.ty.a.terms, ty) {
            for &found in self.sol.door.inherent(head, name.sym) {
                let (container, within) = match found {
                    Member::Fn(id) => (self.sol.func(id).container, self.sol.func(id).within),
                    Member::Const(id) => (self.sol.const_(id).container, self.sol.const_(id).within),
                };
                let Container::Impl(imp) = container else { continue };
                if !self.sol.door.is_visible(within) {
                    continue;
                }
                let item = self.sol.door.inherent_impl(imp);
                if !self.sol.ty.fits(item.self_ty.erased, ty) {
                    continue;
                }
                let fits = self.sol.trying(|sol| {
                    let first = sol.s.fresh.len();
                    let args = sol.ty.vars_for(&item.generics.kinds);
                    let own = sol.inst(item.self_ty.erased, args);
                    sol.ty.unify(own, ty) && {
                        sol.need(&item.needs, args);
                        sol.eval(first) != Tri::No
                    }
                });
                if fits && !self.sol.passes_over(found, round) {
                    return Some(found);
                }
            }
        }
        None
    }
    /// Where the traits are looked up of which this may be an item.
    pub fn scopes_of(&self, name: Tok) -> Scopes {
        Scopes { around: self.scope_id(), of_macro: self.s.tape.scope_of(name.mark) }
    }
    /// An item of a trait in scope that the type has.
    fn member_of_scope(&mut self, ty: Ty, name: Tok, round: &mut Round) -> Result<(Member, Source, Option<Ty>), Wrong> {
        let scope = self.scopes_of(name);
        let mut found = None;
        let around = self.sol.door.traits_with(scope.around, name.sym);
        let of_macro = scope
            .of_macro
            .map_or(&[][..], |scope| self.sol.door.traits_with(scope, name.sym));
        for &of in around.iter().chain(of_macro.iter().filter(|of| !around.contains(of))) {
            let item = self.sol.trait_(of);
            let Some(is) = item_named(item, name.sym) else { continue };
            let mut args = vec![ty];
            while args.len() < item.generics.kinds.len() {
                args.push(self.sol.ty.var_for(item.generics.kinds[args.len()]))
            }
            let args = self.sol.ty.make_list(&args);
            if self.sol.holds(of, args) == Tri::No || self.sol.passes_over(is, round) {
                continue;
            }
            if found.is_some() {
                return Err(Wrong::Ambiguous);
            }
            found = Some((is, Source::Known(args), None));
        }
        found.ok_or(Wrong::NoSuchMember)
    }
    /// The constant that `Type::NAME` is, with the arguments of its impl or trait.
    pub fn member_const(&mut self, self_ty: Ty, of: Option<(TraitId, Tys)>, name: Tok) -> Option<(ConstId, Tys)> {
        let (Member::Const(id), source, known) = self.member(self_ty, of, name, self.at - 1)? else {
            return None;
        };
        Some((id, self.const_args(id, source, known)))
    }
    pub fn const_args(&mut self, id: ConstId, source: Source, known: Option<Ty>) -> Tys {
        let item = self.sol.const_(id);
        match (item.container, source) {
            (Container::Trait(of), Source::Known(args)) => {
                let kinds = &item.generics.kinds;
                let mut all = self.sol.ty.list(args).to_vec();
                while all.len() < kinds.len() {
                    all.push(self.sol.ty.var_for(kinds[all.len()]))
                }
                let of_trait = self.sol.trait_(of).generics.kinds.len();
                let of_trait = self.sol.ty.make_list(&all[..of_trait]);
                self.need_trait(of, of_trait, None);
                self.sol.ty.make_list(&all)
            }
            (Container::Impl(imp), _) => {
                let args = self.sol.ty.vars_for(&item.generics.kinds);
                if let Some(ty) = known {
                    let own = self.sol.door.inherent_impl(imp).self_ty.erased;
                    let own = self.sol.inst(own, args);
                    self.sol.ty.unify(own, ty);
                    self.flush();
                }
                args
            }
            _ => Tys::NONE,
        }
    }

    /// All type arguments of a function: `of` tells those of its impl or trait, those at `own` were written.
    pub fn fn_args(&mut self, id: FnId, of: Source, self_ty: Option<Ty>, own: Option<u32>, _: u32) -> Tys {
        let func = self.sol.func(id);
        let mut args = self.sol.method_args(id, of);
        if let Some(own) = own {
            let (outer, written) = match func.container {
                Container::Constructor(adt, _) => (0, self.args_of_adt(own, adt)),
                _ => {
                    let outer = func.generics.outer;
                    (outer, self.args_at(own, &func.generics, outer))
                }
            };
            let mut all = self.sol.ty.list(args).to_vec();
            for i in 0..written.len {
                all[outer + i as usize] = self.sol.ty.item(written, i)
            }
            args = self.sol.ty.make_list(&all);
        }
        if let (Some(ty), Container::Impl(imp)) = (self_ty, func.container) {
            let own = self.sol.door.inherent_impl(imp).self_ty.erased;
            let own = self.sol.inst(own, args);
            self.sol.ty.unify(own, ty);
        }
        args
    }
    /// What the function demands. The first of a trait's function is that of the trait itself: the callee wants its
    /// impl.
    pub fn need_fn(&mut self, id: FnId, args: Tys, callee: Option<CalleeId>) {
        self.flush();
        let func = self.sol.func(id);
        let here = self.here();
        self.sol.need_fn(func, args, here, callee);
    }

    /// Whether all fields of a tuple struct or variant are visible here, so that its name stands for a function and a
    /// pattern.
    pub fn may_construct(&self, of: &Variant, at: u32) -> bool {
        !self.sol.door.is_open(of.is_open) && of.fields.iter().all(|field| self.is_visible_at(at, field.within))
    }
    /// Is an item visible for the one who has written this token: the body, or a `macro` that it calls?
    pub fn is_visible_at(&self, at: u32, within: Option<ModuleId>) -> bool {
        let from = self.s.tape.scope_of(self.s.tape.tok(at).mark);
        self.sol.door.is_visible_from(from, within)
    }
    fn constructor_of(&mut self, adt: AdtId, variant: u32, at: u32) -> Option<FnId> {
        let variant = self.sol.adt(adt).variants.get(variant as usize)?;
        let id = variant.constructor?;
        if !self.may_construct(variant, at) {
            self.error(Wrong::PrivateField, at)
        }
        Some(id)
    }
    /// The function that a path names, with its arguments. `None`: it is no function, or an error.
    pub fn path_fn(&mut self, path: &Path0, at: u32) -> Option<(FnId, Tys)> {
        let (id, args) = match path {
            Path0::Def(Def::Fn(id), args) => return Some((*id, self.fn_args(*id, Source::Trait, None, args.own, at))),
            Path0::Def(Def::Adt(adt), args) => (self.constructor_of(*adt, 0, at)?, args),
            Path0::Def(Def::Variant(adt, variant), args) => (self.constructor_of(*adt, *variant, at)?, args),
            Path0::Member { self_ty, of, name, own } => {
                let (Member::Fn(id), source, known) = self.member(*self_ty, *of, *name, at)? else {
                    return None;
                };
                return Some((id, self.fn_args(id, source, known, *own, at)));
            }
            _ => return None,
        };
        Some((
            id,
            match args.of_type {
                Some(args) => args,
                None => self.fn_args(id, Source::Trait, None, args.own, at),
            },
        ))
    }

    /// What a path is as a value.
    pub fn path_val(&mut self, path: Path0, at: u32) -> Val {
        match &path {
            Path0::Error => return self.error_val(),
            Path0::Missing => {
                self.tell_unnamed(at);
                return Val { place: true, ..self.error_val() };
            }
            Path0::Local(local) => return Val { place: true, ..self.local_val(*local) },
            Path0::Def(Def::Const(id), _) => return self.const_val(*id, Tys::NONE),
            Path0::Def(Def::ConstParam(n), _) => {
                let generics = &self.sol.door.body(self.body).generics;
                let ty = generics.const_type(*n as usize).unwrap_or(self.sol.ty.plain.error);
                let ty = self.sol.normal(ty);
                let param = self.sol.ty.mk(TermKind::Param(*n), &[]);
                let op = self.constant(ty, Const::Param(param));
                return self.val(ty, Is::Op(op));
            }
            Path0::Def(def @ (Def::Adt(_) | Def::Variant(..)), args) => {
                let (adt, variant) = match *def {
                    Def::Variant(adt, n) => (adt, n),
                    Def::Adt(adt) => (adt, 0),
                    _ => unreachable!("one of both"),
                };
                let item = self.sol.adt(adt);
                let shape = item.variants.get(variant as usize).map_or(Shape::Named, |v| v.shape);
                if shape == Shape::Unit && (!item.is_enum || matches!(def, Def::Variant(..))) {
                    let tys = match args.of_type {
                        Some(tys) => tys,
                        None => match args.own {
                            Some(own) => self.args_of_adt(own, adt),
                            None => self.sol.ty.vars_for(&item.generics.kinds),
                        },
                    };
                    let ty = self.sol.ty.make(TyKind::Adt(adt, tys));
                    if self.sol.has_drop(adt) {
                        let inst = self.emit_make(ty, variant, ListAt(0), 0);
                        return self.value(ty, inst);
                    }
                    let op = self.constant(
                        ty,
                        if item.is_enum {
                            Const::Tree { variant, parts: Vec::new() }
                        } else {
                            Const::Empty
                        },
                    );
                    return self.val(ty, Is::Op(op));
                }
                if shape != Shape::Tuple {
                    self.error(
                        if matches!(def, Def::Variant(..)) {
                            Wrong::NoTupleStruct
                        } else {
                            Wrong::NotAValue
                        },
                        at,
                    );
                    return self.error_val();
                }
            }
            Path0::Def(Def::Fn(_), _) => {}
            Path0::Member { self_ty, of, name, own } => {
                let Some((found, source, known)) = self.member(*self_ty, *of, *name, at) else {
                    return self.error_val();
                };
                return match found {
                    Member::Const(id) => {
                        let args = self.const_args(id, source, known);
                        self.const_val(id, args)
                    }
                    Member::Fn(id) => {
                        let args = self.fn_args(id, source, known, *own, at);
                        self.fn_val(id, args)
                    }
                };
            }
            Path0::Def(..) => {
                self.error(Wrong::NotAValue, at);
                return self.error_val();
            }
        }
        let Some((id, args)) = self.path_fn(&path, at) else {
            return self.error_val();
        };
        self.fn_val(id, args)
    }
    fn fn_val(&mut self, id: FnId, args: Tys) -> Val {
        self.need_fn(id, args, None);
        let ty = self.sol.ty.make(TyKind::FnDef(id, args));
        let op = self.constant(ty, Const::Empty);
        self.tell_path(PathTo::Value(op));
        self.val(ty, Is::Op(op))
    }
    /// The value of a constant that is named here.
    pub fn constant_item(&mut self, ty: Ty, id: ConstId, args: Tys) -> Operand {
        let op = self.constant(ty, Const::Item(id, args));
        // One of an impl is only evaluated for those who name it, a plain one in any case.
        if self.s.f.live
            && (args.len > 0 || self.sol.const_(id).container != Container::None)
            && let View::Const(at) = op.view()
            && !self.s.f.code.required.contains(&at)
        {
            self.s.f.code.required.push(at)
        }
        op
    }
    pub fn const_val(&mut self, id: ConstId, args: Tys) -> Val {
        let item = self.sol.const_(id);
        let ty = self.sol.inst(item.ty.erased, args);
        self.flush();
        if item.is_static {
            if item.is_unsafe {
                self.place_needs_unsafe(self.told_at)
            }
            // Its address is a constant; it is a place like any other.
            let by_ref = self.sol.ty.make_ref(false, ty);
            let op = self.constant(by_ref, Const::Item(id, args));
            return Val { place: true, ..self.val(ty, Is::Behind(op, by_ref)) };
        }
        let op = self.constant_item(ty, id, args);
        self.tell_path(PathTo::Value(op));
        self.val(ty, Is::Op(op))
    }
}
