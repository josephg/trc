//! Types as they are written. Used for signatures; a lab may use it for the types within bodies.

use crate::token::{Kind, Symbol, Tok};
use crate::types::{IntTy, MakeTy, Ty, TyKind};
use crate::world::{Bound, Def, Generics, ScopeId, Space, TraitId, World};

pub struct TyParser<'a, M> {
    pub world: &'a World,
    pub scope: ScopeId,
    pub toks: &'a [Tok],
    /// The next token.
    pub at: usize,
    /// The first half of the `>>` or `<<` at `at` is used up.
    pub half: bool,
    pub make: &'a mut M,
}

type Res<T> = Result<T, String>;

impl<M: MakeTy> TyParser<'_, M> {
    pub fn peek(&self) -> Kind {
        self.toks.get(self.at).map_or(Kind::End, |t| t.kind)
    }
    pub fn eat(&mut self, kind: Kind) -> bool {
        let found = self.peek() == kind;
        self.at += usize::from(found);
        found
    }
    pub fn expect(&mut self, kind: Kind) -> Res<()> {
        if self.eat(kind) { Ok(()) } else { Err(format!("{kind:?} expected, found {:?}", self.peek())) }
    }
    pub fn ident(&mut self) -> Res<Symbol> {
        let sym = self.toks.get(self.at).map(|t| t.sym);
        self.expect(Kind::Ident)?;
        Ok(sym.expect("a token"))
    }
    /// One `<`, also if it is the half of `<<`.
    fn open_angle(&mut self) -> bool {
        match self.peek() {
            Kind::Shl if !self.half => self.half = true,
            Kind::Shl | Kind::Lt => {
                self.half = false;
                self.at += 1;
            }
            _ => return false,
        }
        true
    }
    /// One `>`, also if it is the half of `>>`.
    pub fn close_angle(&mut self) -> Res<()> {
        match self.peek() {
            Kind::Shr if !self.half => self.half = true,
            Kind::Shr | Kind::Gt => {
                self.half = false;
                self.at += 1;
            }
            other => return Err(format!("`>` expected, found {other:?}")),
        }
        Ok(())
    }
    fn at_close_angle(&self) -> bool {
        matches!(self.peek(), Kind::Gt | Kind::Shr)
    }

    pub fn ty(&mut self) -> Res<Ty> {
        let kind = match self.peek() {
            Kind::OpenNone => {
                self.at += 1;
                let ty = self.ty()?;
                self.expect(Kind::CloseNone)?;
                return Ok(ty);
            }
            Kind::Underscore => {
                self.at += 1;
                return self.make.hole().ok_or("`_` where a type must be written".into());
            }
            Kind::Not => {
                self.at += 1;
                TyKind::Never
            }
            Kind::And | Kind::AndAnd => {
                let double = self.peek() == Kind::AndAnd;
                self.at += 1;
                self.eat(Kind::Lifetime);
                let mutable = self.eat(Kind::Mut);
                let to = self.ty()?;
                let inner = TyKind::Ref { mutable, to };
                if double { TyKind::Ref { mutable: false, to: self.make.make(inner) } } else { inner }
            }
            Kind::OpenParen => {
                self.at += 1;
                let mut tys = Vec::new();
                let mut comma = true;
                while self.peek() != Kind::CloseParen {
                    tys.push(self.ty()?);
                    comma = self.eat(Kind::Comma);
                    if !comma { break }
                }
                self.expect(Kind::CloseParen)?;
                if tys.len() == 1 && !comma { return Ok(tys[0]) }
                TyKind::Tuple(self.make.make_list(&tys))
            }
            Kind::OpenBracket => {
                self.at += 1;
                let of = self.ty()?;
                let kind = if self.eat(Kind::Semi) {
                    let len = self.toks.get(self.at).filter(|t| t.kind == Kind::Int).map(|t| self.world.symbols.literal(t.sym));
                    let Some(&crate::token::Literal::Int(len, _)) = len else { return Err("the length of an array is a literal here".into()) };
                    self.at += 1;
                    TyKind::Array(of, len)
                } else {
                    TyKind::Slice(of)
                };
                self.expect(Kind::CloseBracket)?;
                kind
            }
            Kind::For => {
                self.for_lifetimes()?;
                return self.ty();
            }
            Kind::Fn => {
                self.at += 1;
                self.expect(Kind::OpenParen)?;
                let mut tys = Vec::new();
                while self.peek() != Kind::CloseParen {
                    if matches!(self.peek(), Kind::Ident | Kind::Underscore) && self.toks.get(self.at + 1).is_some_and(|t| t.kind == Kind::Colon) {
                        self.at += 2;
                    }
                    tys.push(self.ty()?);
                    if !self.eat(Kind::Comma) { break }
                }
                self.expect(Kind::CloseParen)?;
                tys.push(self.result()?);
                TyKind::FnPtr(self.make.make_list(&tys))
            }
            Kind::Impl => {
                self.at += 1;
                let ty = self.make.impl_trait().ok_or("`impl Trait` is for parameters only here")?;
                let bounds = self.bounds(ty)?;
                self.make.also(bounds);
                return Ok(ty);
            }
            Kind::Dyn => {
                self.at += 1;
                let mut kind = None;
                loop {
                    if !self.eat(Kind::Lifetime) {
                        let (of, mut args, assocs) = self.trait_ref(None)?;
                        if !assocs.is_empty() || kind.is_some() { return Err("`dyn` has one trait and no associated types here".into()) }
                        args.remove(0);
                        kind = Some(TyKind::Dyn(of, self.make.make_list(&args)));
                    }
                    if !self.eat(Kind::Plus) { break }
                }
                kind.ok_or("`dyn` without a trait")?
            }
            Kind::Lt | Kind::Shl => {
                self.open_angle();
                let self_ty = self.ty()?;
                self.expect(Kind::As)?;
                let (of, args, _) = self.trait_ref(Some(self_ty))?;
                self.close_angle()?;
                self.expect(Kind::PathSep)?;
                let name = self.ident()?;
                return self.assoc(of, &args, name);
            }
            Kind::SelfType => {
                self.at += 1;
                let ty = self.world.self_ty(self.scope).ok_or("no `Self` here")?;
                return self.assoc_after(ty);
            }
            Kind::Ident => return self.path(),
            other => return Err(format!("no type starts with {other:?}")),
        };
        Ok(self.make.make(kind))
    }

    /// `-> ty`, or `()`.
    pub fn result(&mut self) -> Res<Ty> {
        if self.eat(Kind::Arrow) { return self.ty() }
        let unit = self.make.make_list(&[]);
        Ok(self.make.make(TyKind::Tuple(unit)))
    }

    fn for_lifetimes(&mut self) -> Res<()> {
        if self.eat(Kind::For) {
            self.expect(Kind::Lt)?;
            while matches!(self.peek(), Kind::Lifetime | Kind::Comma) { self.at += 1 }
            self.close_angle()?;
        }
        Ok(())
    }

    fn path(&mut self) -> Res<Ty> {
        let name = self.ident()?;
        let mut def = self.world.name(self.scope, Space::Types, name);
        while let Some(Def::Module(module)) = def {
            self.expect(Kind::PathSep)?;
            let name = self.ident()?;
            def = self.world.name_in(module, Space::Types, name);
        }
        match def {
            Some(Def::Param(n)) => {
                let ty = self.make.make(TyKind::Param(n));
                self.assoc_after(ty)
            }
            Some(Def::Adt(adt)) => {
                let args = self.generic_args(&[])?;
                let args = self.fill_up(&self.world.adts[adt.index()].generics, args, 0)?;
                let args = self.make.make_list(&args);
                Ok(self.make.make(TyKind::Adt(adt, args)))
            }
            Some(_) => Err(format!("`{}` is not a type", self.world.text(name))),
            None => {
                let kind = match self.world.text(name) {
                    "bool" => TyKind::Bool,
                    "char" => TyKind::Char,
                    "str" => TyKind::Str,
                    other => TyKind::Int(IntTy::from_name(other).ok_or(format!("no type `{other}`"))?),
                };
                Ok(self.make.make(kind))
            }
        }
    }

    /// `T::Name`: the trait is that of a bound of `T`.
    fn assoc_after(&mut self, ty: Ty) -> Res<Ty> {
        if self.peek() != Kind::PathSep || self.toks.get(self.at + 1).is_none_or(|t| t.kind != Kind::Ident) { return Ok(ty) }
        self.at += 1;
        let name = self.ident()?;
        for bound in self.world.bounds(self.scope) {
            let Bound::Trait(of, args) = *bound else { continue };
            let args = self.make.shared(self.world).list(args).to_vec();
            if args[0] == ty && self.world.assoc_named(of, name).is_some_and(|(_, from)| from.is_none()) {
                return self.assoc(of, &args, name);
            }
        }
        Err(format!("no bound tells what `{}` is", self.world.text(name)))
    }

    fn assoc(&mut self, of: TraitId, args: &[Ty], name: Symbol) -> Res<Ty> {
        let (assoc, None) = self.world.assoc_named(of, name).ok_or("no such associated type")? else {
            return Err("an associated type of a supertrait is written with that trait here".into());
        };
        let args = self.make.make_list(args);
        Ok(self.make.assoc(self.world, assoc, args))
    }

    /// `<A, B>` or `::<A, B>`, if it is there.
    pub fn generic_args(&mut self, before: &[Ty]) -> Res<Vec<Ty>> {
        let mut args = before.to_vec();
        if self.peek() == Kind::PathSep && self.toks.get(self.at + 1).is_some_and(|t| matches!(t.kind, Kind::Lt | Kind::Shl)) { self.at += 1 }
        if !self.open_angle() { return Ok(args) }
        while !self.at_close_angle() {
            if !self.eat(Kind::Lifetime) { args.push(self.ty()?) }
            if !self.eat(Kind::Comma) { break }
        }
        self.close_angle()?;
        Ok(args)
    }

    /// Adds defaults, or holes, for arguments that were left out. `args` begin with parameter `from`.
    pub fn fill_up(&mut self, generics: &Generics, mut args: Vec<Ty>, from: usize) -> Res<Vec<Ty>> {
        let wanted = generics.names.len() - generics.unnamed - from;
        if args.len() > wanted { return Err("too many type arguments".into()) }
        while args.len() < wanted {
            let default = generics.defaults.get(from + args.len()).copied().flatten();
            let ty = match default {
                // `= Self` is the only default with a parameter in it.
                Some(ty) if self.make.shared(self.world).kind(ty) == TyKind::Param(0) => args[0],
                Some(ty) => ty,
                None => self.make.hole().ok_or("type arguments are missing")?,
            };
            args.push(ty);
        }
        Ok(args)
    }

    /// `Trait<A, Name = B>` or `Fn(A) -> B`: the trait, its arguments with `Self` first, and what was said of its
    /// associated types.
    #[allow(clippy::type_complexity)]
    pub fn trait_ref(&mut self, self_ty: Option<Ty>) -> Res<(TraitId, Vec<Ty>, Vec<(crate::types::AssocId, Ty)>)> {
        self.for_lifetimes()?;
        let mut scope = self.scope;
        let name = loop {
            let name = self.ident()?;
            if self.peek() != Kind::PathSep || self.toks.get(self.at + 1).is_none_or(|t| t.kind != Kind::Ident) { break name }
            let Some(Def::Module(module)) = self.world.name(scope, Space::Types, name) else { return Err("no such module".into()) };
            scope = module;
            self.at += 1;
        };
        let Some(Def::Trait(of)) = self.world.name(scope, Space::Types, name) else {
            return Err(format!("no trait `{}`", self.world.text(name)));
        };
        let placeholder = self_ty.unwrap_or(Ty(0));
        let mut args = vec![placeholder];
        let mut assocs = Vec::new();
        if self.eat(Kind::OpenParen) {
            let mut params = Vec::new();
            while self.peek() != Kind::CloseParen {
                params.push(self.ty()?);
                if !self.eat(Kind::Comma) { break }
            }
            self.expect(Kind::CloseParen)?;
            let params = self.make.make_list(&params);
            args.push(self.make.make(TyKind::Tuple(params)));
            let ret = self.result()?;
            let output = self.world.traits[self.world.lang.fn_once.index()].assocs[0];
            assocs.push((output, ret));
        } else if self.open_angle() {
            while !self.at_close_angle() {
                if self.peek() == Kind::Ident && self.toks.get(self.at + 1).is_some_and(|t| t.kind == Kind::Eq) {
                    let name = self.ident()?;
                    self.at += 1;
                    let (assoc, _) = self.world.assoc_named(of, name).ok_or("no such associated type")?;
                    assocs.push((assoc, self.ty()?));
                } else if !self.eat(Kind::Lifetime) {
                    args.push(self.ty()?);
                }
                if !self.eat(Kind::Comma) { break }
            }
            self.close_angle()?;
        }
        let args = self.fill_up(&self.world.traits[of.index()].generics, args, 0)?;
        Ok((of, args, assocs))
    }

    /// `A + B<C>` behind `self_ty:`. `?Sized` and lifetimes are read and dropped.
    pub fn bounds(&mut self, self_ty: Ty) -> Res<Vec<Bound>> {
        let mut out = Vec::new();
        loop {
            match self.peek() {
                Kind::Lifetime => self.at += 1,
                Kind::Question => self.at += 2,
                Kind::Ident | Kind::For => {
                    if self.toks[self.at].kind == Kind::Ident && self.world.text(self.toks[self.at].sym) == "Sized" {
                        self.at += 1;
                    } else {
                        let (of, args, assocs) = self.trait_ref(Some(self_ty))?;
                        let args = self.make.make_list(&args);
                        out.push(Bound::Trait(of, args));
                        for (assoc, ty) in assocs {
                            // `Fn(A) -> B` speaks of `FnOnce::Output`; both have the same arguments.
                            out.push(Bound::Assoc(assoc, args, ty));
                        }
                    }
                }
                _ => {}
            }
            if !self.eat(Kind::Plus) { return Ok(out) }
        }
    }

}
