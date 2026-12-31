//! Types of one body and what is known of them: the variables and terms of the solver's `Asker`, as the checker reads
//! them. Nothing here can write code or names, so a trial leaves no trace.

use crate::items::ParamKind;
use crate::types::{kind, length_of, mutability, IntTy, Ty, TyKind, Tys, TysAt};
use derust_traits::ids::Crates;
use derust_traits::items::Items;
use derust_traits::known::{Mode, Rules};
use derust_traits::solve::Asker;
use derust_traits::term::{Flags, FnHeader, Global, Kind as TermKind, Primitive, Settled, VarKind};

/// Types that the checker itself speaks of.
#[derive(Clone, Copy)]
pub struct Plain {
    pub unit: Ty,
    pub bool: Ty,
    pub char: Ty,
    pub str: Ty,
    pub str_ref: Ty,
    pub never: Ty,
    pub erased: Ty,
    pub error: Ty,
    /// What stands before the parameters of `fn(..)`, and in the signature of a closure.
    pub rust_fn: FnHeader,
    pub closure_fn: FnHeader,
}
impl Plain {
    pub fn new(global: &Global) -> Plain {
        let str = global.primitive(Primitive::Str);
        let safe = |abi: &str| FnHeader { abi: derust_traits::term::Abi::of(abi), safe: true, variadic: false };
        Plain {
            unit: global.unit(),
            bool: global.primitive(Primitive::Bool),
            char: global.primitive(Primitive::Char),
            str,
            str_ref: global.str_ref(),
            never: global.primitive(Primitive::Never),
            erased: global.erased(),
            error: global.error(),
            rust_fn: safe("Rust"),
            closure_fn: safe("rust-call"),
        }
    }
}

/// What a body notes of its variables, how much of it.
pub struct Told {
    nevers: usize,
    numbers: usize,
}

/// It stays with the worker, and is emptied for each body.
pub struct Infer<'w, W> {
    global: &'w Global,
    pub plain: Plain,
    pub a: Asker<'w, W>,
    /// Lists of types that belong to no term yet.
    lists: Vec<Ty>,
    /// Variables to which a `!` came: they are `!` if nothing else is told.
    nevers: Vec<Ty>,
    /// Variables for numbers.
    numbers: Vec<Ty>,
    /// By variable: the token where it came up.
    pub toks: Vec<u32>,
    pub tok: u32,
}

impl<'w, W: Items> Infer<'w, W> {
    /// `sees`: the crates that the one of the bodies sees.
    pub fn new(items: &'w W, sees: &'w Crates) -> Self {
        let mut a = Asker::new(items, Rules::Old, Mode::Check);
        a.sees = Some(sees);
        let global = items.terms();
        Infer {
            global,
            plain: Plain::new(global),
            a,
            lists: Vec::new(),
            nevers: Vec::new(),
            numbers: Vec::new(),
            toks: Vec::new(),
            tok: 0,
        }
    }
    pub fn clear(&mut self) {
        self.a.next_body();
        self.lists.clear();
        self.nevers.clear();
        self.numbers.clear();
        self.toks.clear();
        self.tok = 0;
    }

    /// It has no parameter and no associated type.
    pub fn is_fixed(&self, ty: Ty) -> bool {
        !self.a.terms.has(ty, Flags::PARAM.or(Flags::ASSOC).or(Flags::VAR))
    }

    /// What the term is as it stands.
    #[inline]
    pub fn raw(&self, ty: Ty) -> TyKind {
        kind(&self.a.terms, ty)
    }
    /// The type that this one is known to be, or an open variable.
    #[inline]
    pub fn shallow(&self, ty: Ty) -> Ty {
        self.a.shallow(ty)
    }
    pub fn is_raw_pointer(&self, ty: Ty) -> bool {
        matches!(self.kind(ty), TyKind::Ptr { .. })
    }
    /// Whether the open type `var` is anywhere in `ty`.
    pub fn mentions(&self, ty: Ty, var: Ty) -> bool {
        let ty = self.shallow(ty);
        ty == var
            || self.a.terms.has(ty, Flags::VAR)
                && self.a.terms.children(ty).iter().any(|part| self.mentions(*part, var))
    }
    #[inline]
    pub fn kind(&self, ty: Ty) -> TyKind {
        self.raw(self.shallow(ty))
    }
    /// What it is, without its parts: quicker than `kind` for who only asks which kind it is.
    #[inline]
    pub fn head(&self, ty: Ty) -> TermKind {
        self.a.terms.kind(self.shallow(ty))
    }
    /// With all that is known put in.
    #[inline]
    pub fn resolve(&mut self, ty: Ty) -> Ty {
        self.a.resolve(ty)
    }

    /// A type of a body that is done. A lifetime that a `for` gave it while it was compared is as good as any.
    pub fn closed(&mut self, ty: Ty) -> Ty {
        let ty = self.a.resolve(ty);
        self.a.without_trial(ty)
    }
    /// The type as it stands in finished code, with what is behind the opaque types that the body defines. `is_open`
    /// becomes true if nothing has told all of it: then the code may not leave, as others know nothing of its
    /// variables.
    pub fn finished(&mut self, ty: Ty, hidden: &[(Ty, Ty)], is_open: &mut bool) -> Ty {
        let ty = if ty.is_local() { self.closed(ty) } else { ty };
        *is_open |= ty.is_local() && self.a.terms.has(ty, Flags::VAR);
        let ty = self.with_hidden(ty, hidden);
        // What was opened with lifetimes of this body has them still. No other place knows these.
        if !ty.is_local() {
            return ty;
        }
        let erased = self.plain.erased;
        self.a
            .terms
            .map(ty, &mut |terms, part, _| matches!(terms.kind(part), TermKind::LifetimeVar(_)).then_some(erased))
    }
    /// The same for code that leaves. One that stays open becomes an error, as its number means nothing outside.
    pub fn settled(&mut self, ty: Ty, hidden: &[(Ty, Ty)], is_open: &mut bool) -> Settled {
        if !ty.is_local() && hidden.is_empty() {
            return ty.settled();
        }
        let ty = self.finished(ty, hidden, is_open);
        if ty.is_local() { Ty::ERROR.settled() } else { ty.settled() }
    }
    /// With these types in the place of the opaque ones that they are behind.
    pub fn with_hidden(&mut self, ty: Ty, hidden: &[(Ty, Ty)]) -> Ty {
        if hidden.is_empty() || !self.a.terms.has(ty, Flags::OPAQUE) {
            return ty;
        }
        self.a
            .terms
            .map(ty, &mut |_, part, _| hidden.iter().find(|(opaque, _)| *opaque == part).map(|(_, ty)| *ty))
    }

    pub fn list(&self, tys: Tys) -> &[Ty] {
        match tys.at {
            TysAt::List(at) => &self.lists[at as usize..][..tys.len as usize],
            TysAt::Term(ty) => self.a.terms.children(ty),
        }
    }
    pub fn item(&self, tys: Tys, i: u32) -> Ty {
        self.list(tys)[i as usize]
    }
    pub fn make_list(&mut self, tys: &[Ty]) -> Tys {
        self.lists.extend_from_slice(tys);
        self.list_from(self.lists.len() - tys.len())
    }
    /// What was added to the lists since they were so long.
    fn list_from(&self, at: usize) -> Tys {
        Tys { at: TysAt::List(at as u32), len: (self.lists.len() - at) as u32 }
    }
    /// All children of this term.
    pub fn kids(&self, ty: Ty) -> Tys {
        Tys { at: TysAt::Term(ty), len: self.a.terms.children(ty).len() as u32 }
    }

    pub fn mk(&mut self, k: TermKind, kids: &[Ty]) -> Ty {
        self.a.terms.make(k, kids)
    }
    pub fn with(&mut self, k: TermKind, args: Tys) -> Ty {
        match args.at {
            TysAt::List(at) => self.a.terms.make(k, &self.lists[at as usize..][..args.len as usize]),
            TysAt::Term(ty) => self.a.terms.make_with_children_of(k, ty),
        }
    }
    pub fn make(&mut self, kind: TyKind) -> Ty {
        match kind {
            TyKind::Bool => self.plain.bool,
            TyKind::Char => self.plain.char,
            TyKind::Str => self.plain.str,
            TyKind::Never => self.plain.never,
            TyKind::Int(int) => self.int(int),
            TyKind::Float(p) => self.global.primitive(p),
            TyKind::Tuple(tys) => self.with(TermKind::Tuple, tys),
            TyKind::Array(of, len) => self.mk(TermKind::Array, &[of, len]),
            TyKind::Slice(of) => self.mk(TermKind::Slice, &[of]),
            TyKind::Ref { mutable, to } => self.make_ref(mutable, to),
            TyKind::Ptr { mutable, to } => self.mk(TermKind::Pointer(mutability(mutable)), &[to]),
            TyKind::Adt(adt, tys) => self.with(TermKind::Adt(adt), tys),
            TyKind::Param(n) => self.mk(TermKind::Param(n), &[]),
            TyKind::FnDef(id, tys) => self.with(TermKind::Function(id), tys),
            TyKind::Coroutine(d, tys) => self.with(TermKind::Coroutine(d), tys),
            TyKind::Assoc(assoc, tys) => self.with(TermKind::Assoc(assoc), tys),
            TyKind::Opaque(d, tys) => self.with(TermKind::Opaque(d), tys),
            TyKind::Error => self.plain.error,
            TyKind::Closure(..) | TyKind::FnPtr(_) | TyKind::Dyn(..) | TyKind::Var(_) | TyKind::Other => {
                unreachable!("made where all of it is known")
            }
        }
    }
    pub fn int(&self, int: IntTy) -> Ty {
        self.global.primitive(int.primitive())
    }
    pub fn make_ref(&mut self, mutable: bool, to: Ty) -> Ty {
        self.a.terms.reference(mutability(mutable), to)
    }
    pub fn make_tuple(&mut self, tys: &[Ty]) -> Ty {
        self.mk(TermKind::Tuple, tys)
    }
    pub fn make_array(&mut self, of: Ty, len: u64) -> Ty {
        let len = self.global.length(len);
        self.mk(TermKind::Array, &[of, len])
    }
    pub fn len_of(&self, len: Ty) -> Option<u64> {
        length_of(self.global, self.shallow(len))
    }
    pub fn error(&mut self) -> Ty {
        self.plain.error
    }

    pub fn var(&mut self) -> Ty {
        self.new_var(VarKind::Type)
    }
    pub fn int_var(&mut self) -> Ty {
        self.new_var(VarKind::Integer)
    }
    pub fn float_var(&mut self) -> Ty {
        self.new_var(VarKind::Float)
    }
    pub fn const_var(&mut self) -> Ty {
        self.new_var(VarKind::Const)
    }
    pub fn var_for(&mut self, param: ParamKind) -> Ty {
        match param {
            ParamKind::Lifetime => self.plain.erased,
            ParamKind::Type => self.new_var(VarKind::Type),
            ParamKind::Const => self.new_var(VarKind::Const),
        }
    }
    fn new_var(&mut self, kind: VarKind) -> Ty {
        let at = self.a.variables();
        if self.toks.len() <= at {
            self.toks.resize(at + 1, 0)
        }
        self.toks[at] = self.tok;
        let var = self.a.variable(kind);
        if matches!(kind, VarKind::Integer | VarKind::Float) {
            self.numbers.push(var)
        }
        var
    }
    /// Variables for these parameters, as a list.
    pub fn vars_for(&mut self, kinds: &[ParamKind]) -> Tys {
        let at = self.lists.len();
        for &kind in kinds {
            let var = self.var_for(kind);
            self.lists.push(var);
        }
        self.list_from(at)
    }

    /// The same with all that is known put in.
    pub fn resolve_all(&mut self, tys: Tys) -> Tys {
        if !self.list(tys).iter().any(|ty| self.a.terms.has(*ty, Flags::VAR)) {
            return tys;
        }
        let at = self.lists.len();
        for i in 0..tys.len {
            let ty = self.item(tys, i);
            let ty = self.resolve(ty);
            self.lists.push(ty);
        }
        self.list_from(at)
    }
    /// These arguments, and variables for the parameters that come after them.
    pub fn vars_after(&mut self, known: Tys, kinds: &[ParamKind]) -> Tys {
        if known.len as usize == kinds.len() {
            return known;
        }
        // Making variables adds nothing to the lists.
        let at = self.lists.len();
        for i in 0..known.len {
            self.lists.push(self.item(known, i))
        }
        for &kind in &kinds[known.len as usize..] {
            let var = self.var_for(kind);
            self.lists.push(var);
        }
        self.list_from(at)
    }

    /// The open variable that a type is; and whether it is known to be an integer.
    pub fn open_var(&self, ty: Ty) -> Option<(u32, bool)> {
        match self.a.terms.kind(self.shallow(ty)) {
            TermKind::TypeVar(n) => Some((n, false)),
            TermKind::IntVar(n) => Some((n, true)),
            _ => None,
        }
    }
    /// Nothing at all is known of it, not even that it is a number.
    pub fn is_open(&self, ty: Ty) -> bool {
        matches!(self.a.terms.kind(self.shallow(ty)), TermKind::TypeVar(_))
    }
    pub fn is_int(&self, ty: Ty) -> bool {
        matches!(self.a.terms.kind(self.shallow(ty)), TermKind::Primitive(p) if p.is_integer())
            || matches!(self.a.terms.kind(self.shallow(ty)), TermKind::IntVar(_))
    }
    pub fn is_float(&self, ty: Ty) -> bool {
        matches!(self.a.terms.kind(self.shallow(ty)), TermKind::Primitive(p) if p.is_float())
            || matches!(self.a.terms.kind(self.shallow(ty)), TermKind::FloatVar(_))
    }

    /// The first open variable in it.
    pub fn first_open(&mut self, ty: Ty) -> Option<u32> {
        let ty = self.resolve(ty);
        let mut all = Vec::new();
        self.a.unbound(ty, &mut all);
        all.first().copied()
    }
    #[inline]
    pub fn has_open(&mut self, ty: Ty) -> bool {
        self.a.terms.has(ty, Flags::VAR) && {
            let ty = self.resolve(ty);
            self.a.terms.has(ty, Flags::VAR)
        }
    }
    pub fn has_error(&mut self, ty: Ty) -> bool {
        if !self.a.terms.has(ty, Flags::VAR.or(Flags::ERROR)) {
            return false;
        }
        let ty = self.resolve(ty);
        self.a.terms.has(ty, Flags::ERROR)
    }

    /// How many variables there are: later ones have higher numbers.
    pub fn variables(&self) -> usize {
        self.a.variables()
    }
    /// Does the type speak of nothing that is newer than so many variables?
    pub fn is_older(&mut self, ty: Ty, than: usize) -> bool {
        if !self.a.terms.has(ty, Flags::VAR) {
            return true;
        }
        let ty = self.resolve(ty);
        let mut all = Vec::new();
        self.a.unbound(ty, &mut all);
        all.iter().all(|n| (*n as usize) < than)
    }
    /// What has to be taken back after a trial, beside what the solver knows of.
    pub fn told(&self) -> Told {
        Told { nevers: self.nevers.len(), numbers: self.numbers.len() }
    }
    pub fn forget_since(&mut self, before: Told) {
        self.nevers.truncate(before.nevers);
        self.numbers.truncate(before.numbers);
    }

    /// Makes two types one. After `false`, parts may be bound: use a trial if that matters.
    pub fn unify(&mut self, a: Ty, b: Ty) -> bool {
        a == b || self.a.unify(a, b)
    }
    /// In a trial of its own.
    pub fn try_unify(&mut self, a: Ty, b: Ty) -> bool {
        if a == b {
            return true;
        }
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b {
            return true;
        }
        // Two types that are known, and not the same, are not made so by a trial. One that a variable was bound to may
        // have a lifetime of the try that did so.
        let is_known = |ty| !self.a.terms.has(ty, Flags::VAR.or(Flags::ERROR).or(Flags::TOLD_LIFETIME));
        if is_known(a) && is_known(b) && self.a.hidden.is_empty() {
            return false;
        }
        self.a.trying_to(|asker| asker.unify(a, b))
    }
    /// A `!` came to an open type.
    pub fn mark_never(&mut self, ty: Ty) {
        let ty = self.shallow(ty);
        if self.open_var(ty).is_some() && !self.nevers.contains(&ty) {
            self.nevers.push(ty)
        }
    }

    /// Did a `!` come to this open type?
    pub fn is_marked_never(&self, ty: Ty) -> bool {
        self.nevers.iter().any(|never| self.shallow(*never) == ty)
    }

    /// Can a type of a declaration, with parameters, be this one? Quick, and `true` in doubt.
    pub fn fits(&self, pattern: Ty, ty: Ty) -> bool {
        self.a.may_fit(pattern, ty)
    }

    /// Has the body no number whose type is not written, and nothing that only a `!` came to?
    pub fn falls_back_nowhere(&self) -> bool {
        self.numbers.is_empty() && self.nevers.is_empty()
    }
    /// Numbers of which nothing was told are `i32` and `f64`; then what only a `!` came to is `!`, or `()` by the
    /// edition.
    pub fn fall_back(&mut self) {
        let mut numbers = std::mem::take(&mut self.numbers);
        for var in numbers.drain(..) {
            let ty = self.shallow(var);
            match self.a.terms.kind(ty) {
                TermKind::IntVar(_) => {
                    self.a.unify(ty, self.global.primitive(Primitive::I32));
                }
                TermKind::FloatVar(_) => {
                    self.a.unify(ty, self.global.primitive(Primitive::F64));
                }
                _ => {}
            }
        }
        self.numbers = numbers;
        let mut nevers = std::mem::take(&mut self.nevers);
        for ty in nevers.drain(..) {
            if self.is_open(ty) {
                self.a.unify(ty, self.plain.never);
            }
        }
        self.nevers = nevers;
    }
    pub fn length(&self, n: u64) -> Ty {
        self.global.length(n)
    }
}
