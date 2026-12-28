//! Types while running, and which impl a call means. All types are known here, which makes it short.
//! It is for the interpreter alone: how a lab selects is the lab's own matter.

use super::{Run, Frame, Res, wrong};
use crate::code::{ClosureId, ClosureKind};
use crate::types::{AssocId, OwnTypes, Ty, TyKind, Tys, TypesOf};
use crate::world::{AdtId, BodyId, Bound, Container, FnId, ImplId, TraitId};

impl<'a> Run<'a> {
    pub fn unit(&mut self) -> Ty {
        let none = self.types.add_list(&[]);
        self.types.add(TyKind::Tuple(none))
    }

    pub fn show_ty(&self, ty: Ty) -> String {
        // The table is not the world's, so the printer cannot read it; `Debug` of the outermost part is enough.
        match self.types.kind(ty) {
            TyKind::Adt(adt, args) => {
                let args: Vec<_> = self.types.list(args).iter().map(|ty| self.show_ty(*ty)).collect();
                format!("{}<{}>", self.world.text(self.world.adt(adt).name), args.join(", "))
            }
            TyKind::Ref { mutable, to } => format!("&{}{}", if mutable { "mut " } else { "" }, self.show_ty(to)),
            TyKind::Tuple(tys) => format!("({})", self.types.list(tys).iter().map(|ty| self.show_ty(*ty)).collect::<Vec<_>>().join(", ")),
            TyKind::Array(of, len) => format!("[{}; {len}]", self.show_ty(of)),
            TyKind::Slice(of) => format!("[{}]", self.show_ty(of)),
            TyKind::Int(int) => int.name().into(),
            other => format!("{other:?}"),
        }
    }

    pub fn library_name(&self, adt: AdtId) -> Option<&'a str> {
        (adt.index() < self.world.library_adts).then(|| self.world.text(self.world.adt(adt).name))
    }

    /// A type of the running function, with its parameters filled in.
    pub fn ty(&mut self, frame: &Frame<'a>, ty: Ty) -> Res<Ty> {
        let own = frame.code.types.kinds.len() + self.world.types().len();
        if ty.index() >= own { return wrong("no such type") }
        Ok(self.import(Some(frame.body), ty, frame.env))
    }

    pub fn ty_list(&mut self, frame: &Frame<'a>, tys: Tys) -> Res<Tys> {
        let list = TypesOf { world: self.world, own: &frame.code.types }.list(tys);
        let list = list.iter().map(|ty| self.ty(frame, *ty)).collect::<Res<Vec<_>>>()?;
        Ok(self.types.add_list(&list))
    }

    /// A type of the tables (`body` is `None`) or of a body, with `env` for its parameters.
    pub fn import(&mut self, body: Option<BodyId>, ty: Ty, env: Tys) -> Ty {
        let body = body.filter(|_| ty.index() >= self.world.types().len());
        if let Some(&known) = self.imported.get(&(body, ty, env)) { return known }
        const NONE: &OwnTypes = &OwnTypes { kinds: Vec::new(), lists: Vec::new() };
        let from = TypesOf { world: self.world, own: body.map_or(NONE, |body| &self.codes[body.index()].types) };
        let list = |this: &mut Self, tys: Tys| {
            let tys: Vec<Ty> = from.list(tys).iter().map(|ty| this.import(body, *ty, env)).collect();
            this.types.add_list(&tys)
        };
        let kind = match from.kind(ty) {
            TyKind::Param(n) => return self.types.list(env).get(n as usize).copied().unwrap_or_else(|| self.types.add(TyKind::Error)),
            TyKind::Assoc(assoc, tys) => {
                let args = list(self, tys);
                return self.project(assoc, args).unwrap_or_else(|| self.types.add(TyKind::Error));
            }
            TyKind::Closure(id) => {
                let key = (body.expect("a closure is of a body"), id, env);
                let n = self.closures.iter().position(|closure| *closure == key).unwrap_or_else(|| {
                    self.closures.push(key);
                    self.closures.len() - 1
                });
                TyKind::Closure(ClosureId::new(n))
            }
            TyKind::Tuple(tys) => TyKind::Tuple(list(self, tys)),
            TyKind::Adt(adt, tys) => TyKind::Adt(adt, list(self, tys)),
            TyKind::FnDef(id, tys) => TyKind::FnDef(id, list(self, tys)),
            TyKind::FnPtr(tys) => TyKind::FnPtr(list(self, tys)),
            TyKind::Dyn(of, tys) => TyKind::Dyn(of, list(self, tys)),
            TyKind::Array(of, len) => TyKind::Array(self.import(body, of, env), len),
            TyKind::Slice(of) => TyKind::Slice(self.import(body, of, env)),
            TyKind::Ref { mutable, to } => TyKind::Ref { mutable, to: self.import(body, to, env) },
            kind @ (TyKind::Bool | TyKind::Char | TyKind::Str | TyKind::Never | TyKind::Int(_) | TyKind::Error | TyKind::Var(_)) => kind,
        };
        let new = self.types.add(kind);
        self.imported.insert((body, ty, env), new);
        new
    }

    fn all(&mut self, tys: Tys, holds: impl Fn(&mut Self, Ty) -> bool) -> bool {
        self.types.list(tys).to_vec().into_iter().all(|ty| holds(self, ty))
    }

    pub fn is_copy(&mut self, ty: Ty) -> bool {
        match self.types.kind(ty) {
            TyKind::Bool | TyKind::Char | TyKind::Never | TyKind::Int(_) | TyKind::FnDef(..) | TyKind::FnPtr(_) => true,
            TyKind::Ref { mutable, .. } => !mutable,
            TyKind::Tuple(tys) => self.all(tys, Self::is_copy),
            TyKind::Array(of, _) => self.is_copy(of),
            TyKind::Closure(_) => self.parts(ty, 0).into_iter().all(|ty| self.is_copy(ty)),
            TyKind::Adt(..) => self.find_impl(self.world.lang.copy, &[ty]).is_some(),
            _ => false,
        }
    }

    pub fn needs_drop(&mut self, ty: Ty) -> bool {
        if let Some(&known) = self.glue.get(&ty) { return known }
        let needs = match self.types.kind(ty) {
            TyKind::Adt(adt, _) => match self.library_name(adt) {
                Some("Box" | "Vec" | "String" | "IntoIter") => true,
                Some("Iter" | "IterMut") => false,
                _ => self.drop_impl(ty).is_some() || (0..self.world.adt(adt).variants.len()).any(|variant| {
                    self.parts(ty, variant as u32).into_iter().any(|ty| self.needs_drop(ty))
                }),
            },
            TyKind::Tuple(_) | TyKind::Closure(_) => self.parts(ty, 0).into_iter().any(|ty| self.needs_drop(ty)),
            TyKind::Array(of, _) | TyKind::Slice(of) => self.needs_drop(of),
            TyKind::Dyn(..) => true,
            _ => false,
        };
        self.glue.insert(ty, needs);
        needs
    }

    /// The case's own `drop` for this type.
    pub fn drop_impl(&mut self, ty: Ty) -> Option<(FnId, Tys)> {
        if !matches!(self.types.kind(ty), TyKind::Adt(..)) { return None }
        let (id, env) = self.find_impl(self.world.lang.drop, &[ty])?;
        Some((self.world.impl_(id).fns[0], env))
    }

    /// The impl of a trait for these arguments (`Self` first), and what its parameters are.
    pub fn find_impl(&mut self, of: TraitId, args: &[Ty]) -> Option<(ImplId, Tys)> {
        let key = (of, self.types.add_list(args));
        if let Some(known) = self.found.get(&key) { return *known }
        // Asked again on the way to its own answer, it does not hold.
        self.found.insert(key, None);
        let head = self.world.head(self.types.kind(args[0]));
        let found = self.world.impls(of, head).iter().find_map(|&id| {
            let item = self.world.impl_(id);
            let mut bind = vec![None; item.generics.names.len()];
            let header = self.world.types().list(item.of.expect("of a trait").1);
            if !header.iter().zip(args).all(|(pattern, ty)| self.matches(*pattern, *ty, &mut bind)) { return None }
            // A later bound may tell a parameter that an earlier one needs, so twice.
            let mut open = item.generics.bounds.clone();
            for _ in 0..2 {
                let mut left = Vec::new();
                for bound in open {
                    match self.bound_holds(bound, &mut bind) {
                        Some(true) => {}
                        Some(false) => return None,
                        None => left.push(bound),
                    }
                }
                open = left;
            }
            let env = bind.into_iter().collect::<Option<Vec<Ty>>>()?;
            open.is_empty().then(|| (id, self.types.add_list(&env)))
        });
        self.found.insert(key, found);
        found
    }

    /// `None`: a parameter in it is not known yet.
    fn bound_holds(&mut self, bound: Bound, bind: &mut [Option<Ty>]) -> Option<bool> {
        let (Bound::Trait(_, args) | Bound::Assoc(_, args, _)) = bound;
        // Parameters that are not known are filled with an error type, which is then found in the result.
        let error = self.types.add(TyKind::Error);
        let env: Vec<Ty> = bind.iter().map(|ty| ty.unwrap_or(error)).collect();
        let env = self.types.add_list(&env);
        let args: Vec<Ty> = self.world.types().list(args).iter().map(|ty| self.import(None, *ty, env)).collect();
        if args.iter().any(|ty| self.has_error(*ty)) { return None }
        match bound {
            Bound::Trait(of, _) => Some(self.holds(of, &args)),
            Bound::Assoc(assoc, _, is) => {
                let args = self.types.add_list(&args);
                let ty = self.project(assoc, args)?;
                Some(self.matches(is, ty, bind))
            }
        }
    }

    fn has_error(&self, ty: Ty) -> bool {
        match self.types.kind(ty) {
            TyKind::Error => true,
            TyKind::Tuple(tys) | TyKind::Adt(_, tys) | TyKind::FnDef(_, tys) | TyKind::FnPtr(tys) | TyKind::Dyn(_, tys) => self.types.list(tys).iter().any(|ty| self.has_error(*ty)),
            TyKind::Array(of, _) | TyKind::Slice(of) | TyKind::Ref { to: of, .. } => self.has_error(of),
            _ => false,
        }
    }

    /// Does a type of the tables fit, and what are its parameters then?
    fn matches(&mut self, pattern: Ty, ty: Ty, bind: &mut [Option<Ty>]) -> bool {
        let table = self.world.types();
        let lists = |this: &mut Self, a: Tys, b: Tys, bind: &mut [Option<Ty>]| {
            let b = this.types.list(b).to_vec();
            a.len as usize == b.len() && table.list(a).iter().zip(b).all(|(a, b)| this.matches(*a, b, bind))
        };
        match (table.kind(pattern), self.types.kind(ty)) {
            (TyKind::Param(n), _) => *bind[n as usize].get_or_insert(ty) == ty,
            (TyKind::Assoc(..), _) => {
                let error = self.types.add(TyKind::Error);
                let env: Vec<Ty> = bind.iter().map(|ty| ty.unwrap_or(error)).collect();
                let env = self.types.add_list(&env);
                self.import(None, pattern, env) == ty
            }
            (TyKind::Tuple(a), TyKind::Tuple(b)) | (TyKind::FnPtr(a), TyKind::FnPtr(b)) => lists(self, a, b, bind),
            (TyKind::Adt(x, a), TyKind::Adt(y, b)) => x == y && lists(self, a, b, bind),
            (TyKind::Dyn(x, a), TyKind::Dyn(y, b)) => x == y && lists(self, a, b, bind),
            (TyKind::Array(a, x), TyKind::Array(b, y)) => x == y && self.matches(a, b, bind),
            (TyKind::Slice(a), TyKind::Slice(b)) => self.matches(a, b, bind),
            (TyKind::Ref { mutable: x, to: a }, TyKind::Ref { mutable: y, to: b }) => x == y && self.matches(a, b, bind),
            (a, b) => a == b,
        }
    }

    fn holds(&mut self, of: TraitId, args: &[Ty]) -> bool {
        if self.find_impl(of, args).is_some() { return true }
        let lang = self.world.lang;
        let kind = self.types.kind(args[0]);
        if of == lang.copy { return self.is_copy(args[0]) }
        if of == lang.clone {
            return self.is_copy(args[0]) || match kind {
                TyKind::Tuple(_) | TyKind::Array(..) | TyKind::Closure(_) => self.parts(args[0], 0).into_iter().all(|ty| self.holds(of, &[ty])),
                _ => false,
            };
        }
        if of == lang.fn_once || of == lang.fn_mut || of == lang.fn_ {
            return match kind {
                TyKind::FnDef(..) | TyKind::FnPtr(_) => true,
                TyKind::Closure(id) => {
                    let (body, id, _) = self.closures[id.index()];
                    let own = self.codes[body.index()].fns[id.index()].kind;
                    of == lang.fn_once || own == Some(ClosureKind::Fn) || (of == lang.fn_mut && own == Some(ClosureKind::FnMut))
                }
                TyKind::Ref { mutable, to } => {
                    let inner = if mutable && of != lang.fn_ { lang.fn_mut } else { lang.fn_ };
                    !(mutable && of == lang.fn_) && self.holds(inner, &[to, args[1]])
                }
                _ => false,
            };
        }
        matches!(kind, TyKind::Dyn(is, _) if is == of || self.world.trait_(is).supers.iter().any(|sup| matches!(sup, Bound::Trait(sup, _) if *sup == of)))
    }

    /// `<args[0] as Trait<..>>::Name`
    pub fn project(&mut self, assoc: AssocId, args: Tys) -> Option<Ty> {
        let (of, _) = self.world.assoc(assoc);
        let list = self.types.list(args).to_vec();
        if let Some((id, env)) = self.find_impl(of, &list) {
            let (_, ty) = self.world.impl_(id).assocs.iter().find(|(is, _)| *is == assoc)?;
            return Some(self.import(None, *ty, env));
        }
        if of != self.world.lang.fn_once { return None }
        match self.types.kind(list[0]) {
            TyKind::FnPtr(tys) => self.types.list(tys).last().copied(),
            TyKind::FnDef(id, env) => {
                let ret = self.world.func(id).ret;
                Some(self.import(None, ret, env))
            }
            TyKind::Closure(id) => {
                let (body, id, env) = self.closures[id.index()];
                let ret = *self.codes[body.index()].fns[id.index()].signature.last()?;
                Some(self.import(Some(body), ret, env))
            }
            TyKind::Ref { to, .. } => {
                let args = self.types.add_list(&[to, list[1]]);
                self.project(assoc, args)
            }
            _ => None,
        }
    }

    /// The function with a body that a call runs, and its type arguments. `None`: it is built in.
    pub fn resolve(&mut self, id: FnId, env: Tys) -> Res<Option<(FnId, Tys)>> {
        let func = self.world.func(id);
        let Container::Trait(of) = func.container else { return Ok(func.body.map(|_| (id, env))) };
        let args = self.types.list(env).to_vec();
        let (of_trait, own) = args.split_at(self.world.trait_(of).generics.names.len());
        let Some((found, found_env)) = self.find_impl(of, of_trait) else { return Ok(None) };
        let its = self.world.impl_(found).fns.iter().copied().find(|f| self.world.func(*f).name == func.name);
        if let Some(its) = its.filter(|f| self.world.func(*f).body.is_some()) {
            let env = [self.types.list(found_env), own].concat();
            return Ok(Some((its, self.types.add_list(&env))));
        }
        Ok(func.body.map(|_| (id, env)))
    }
}
