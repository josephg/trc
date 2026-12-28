//! Types of one body and what is known of them: the variables and terms of the solver's `Asker`, as the checker reads
//! them. Nothing here can write code or names, so a trial leaves no trace.

use crate::types::{kind, length, length_of, IntTy, Ty, TyKind, Tys};
use traits::env::EnvId;
use traits::solve::{Asker, Mark, Mode, Rules};
use traits::term::{flag, prim, D, K};
use traits::world::World;

/// Lengths of arrays up to this one are known without a search.
const MOST_LENGTHS: u64 = 64;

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
}
impl Plain {
    pub fn new(world: &World) -> Plain {
        let str = world.prims[prim::STR as usize];
        let g = &world.g;
        Plain {
            unit: world.unit,
            bool: world.prims[0],
            char: world.prims[1],
            str,
            str_ref: g.mk(K::Ref(false), &[world.erased, str]),
            never: world.prims[prim::NEVER as usize],
            erased: world.erased,
            error: g.mk(K::Err, &[]),
        }
    }
}

pub struct Snapshot {
    mark: Mark,
    nevers: usize,
    numbers: usize,
}

/// It stays with the worker, and is emptied for each body.
pub struct Infer<'w> {
    world: &'w World,
    /// By number: the terms of the lengths that are used most.
    lengths: Vec<Ty>,
    pub plain: Plain,
    pub a: Asker<'w>,
    /// Lists of types that belong to no term yet.
    lists: Vec<Ty>,
    /// Variables to which a `!` came: they are `!` if nothing else is told.
    nevers: Vec<Ty>,
    /// Variables for numbers.
    numbers: Vec<Ty>,
    /// By variable: the token where it came up.
    pub toks: Vec<u32>,
    pub tok: u32,
    pub trials: u32,
    /// How many were made in all.
    pub count: u64,
}

impl<'w> Infer<'w> {
    /// `sees`: by number, whether the crate of the bodies sees this one.
    pub fn new(world: &'w World, sees: &'w [bool]) -> Self {
        let mut a = Asker::new(world, Rules::Old, Mode::Check);
        a.sees = Some(sees);
        Infer {
            world,
            lengths: (0..=MOST_LENGTHS).map(|n| length(world, &[], n)).collect(),
            plain: Plain::new(world),
            a,
            lists: Vec::new(),
            nevers: Vec::new(),
            numbers: Vec::new(),
            toks: Vec::new(),
            tok: 0,
            trials: 0,
            count: 0,
        }
    }
    pub fn clear(&mut self) {
        self.a.next_body();
        self.lists.clear();
        self.nevers.clear();
        self.numbers.clear();
        self.toks.clear();
        (self.tok, self.trials, self.count) = (0, 0, 0);
    }

    /// It has no parameter and no associated type.
    pub fn is_fixed(&self, ty: Ty) -> bool {
        !self.a.ts.has(ty, flag::PARAM | flag::ALIAS | flag::VAR)
    }

    /// What the term is as it stands.
    #[inline]
    pub fn raw(&self, ty: Ty) -> TyKind {
        kind(&self.a.ts, ty)
    }
    /// The type that this one is known to be, or an open variable.
    #[inline]
    pub fn shallow(&self, ty: Ty) -> Ty {
        self.a.shallow(ty)
    }
    #[inline]
    pub fn kind(&self, ty: Ty) -> TyKind {
        self.raw(self.shallow(ty))
    }
    /// With all that is known put in.
    pub fn resolve(&mut self, ty: Ty) -> Ty {
        self.a.resolve(ty)
    }

    pub fn list(&self, tys: Tys) -> &[Ty] {
        if tys.skip == Tys::LIST {
            return &self.lists[tys.at as usize..][..tys.len as usize];
        }
        &self.a.ts.kids(Ty(tys.at))[tys.skip as usize..][..tys.len as usize]
    }
    pub fn item(&self, tys: Tys, i: u32) -> Ty {
        self.list(tys)[i as usize]
    }
    pub fn make_list(&mut self, tys: &[Ty]) -> Tys {
        self.lists.extend_from_slice(tys);
        Tys {
            at: (self.lists.len() - tys.len()) as u32,
            len: tys.len() as u32,
            skip: Tys::LIST,
        }
    }
    /// All children of this term.
    pub fn kids(&self, ty: Ty) -> Tys {
        Tys { at: ty.0, len: self.a.ts.kids(ty).len() as u32, skip: 0 }
    }

    pub fn mk(&mut self, k: K, kids: &[Ty]) -> Ty {
        self.a.ts.mk(k, kids)
    }
    pub fn with(&mut self, k: K, args: Tys) -> Ty {
        if args.skip != Tys::LIST {
            let mut few = [Ty(0); 8];
            let list = self.list(args);
            if list.len() > few.len() {
                let list = list.to_vec();
                return self.a.ts.mk(k, &list);
            }
            let len = list.len();
            few[..len].copy_from_slice(list);
            return self.a.ts.mk(k, &few[..len]);
        }
        let list = &self.lists[args.at as usize..][..args.len as usize];
        self.a.ts.mk(k, list)
    }
    pub fn make(&mut self, kind: TyKind) -> Ty {
        match kind {
            TyKind::Bool => self.plain.bool,
            TyKind::Char => self.plain.char,
            TyKind::Str => self.plain.str,
            TyKind::Never => self.plain.never,
            TyKind::Int(int) => self.int(int),
            TyKind::Float(p) => self.world.prims[p as usize],
            TyKind::Tuple(tys) => self.with(K::Tuple, tys),
            TyKind::Array(of, len) => self.mk(K::Array, &[of, len]),
            TyKind::Slice(of) => self.mk(K::Slice, &[of]),
            TyKind::Ref { mutable, to } => self.make_ref(mutable, to),
            TyKind::Ptr { mutable, to } => self.mk(K::Ptr(mutable), &[to]),
            TyKind::Adt(adt, tys) => self.with(K::Adt(D(adt.0)), tys),
            TyKind::Param(n) => self.mk(K::Param(n), &[]),
            TyKind::FnDef(id, tys) => self.with(K::FnDef(D(id.0)), tys),
            TyKind::Closure(d, tys) => self.with(K::Closure(d), tys),
            TyKind::Assoc(assoc, tys) => self.with(K::Proj(D(assoc.0)), tys),
            TyKind::Opaque(d, tys) => self.with(K::Opaque(d), tys),
            TyKind::Error => self.plain.error,
            TyKind::FnPtr(_) | TyKind::Dyn(..) | TyKind::Var(_) | TyKind::Other => {
                unreachable!("made where all of it is known")
            }
        }
    }
    pub fn int(&self, int: IntTy) -> Ty {
        self.world.prims[int.prim() as usize]
    }
    pub fn make_ref(&mut self, mutable: bool, to: Ty) -> Ty {
        self.a.ts.reference(mutable, self.plain.erased, to)
    }
    pub fn make_tuple(&mut self, tys: &[Ty]) -> Ty {
        self.mk(K::Tuple, tys)
    }
    pub fn make_array(&mut self, of: Ty, len: u64) -> Ty {
        let len = length(self.world, &self.lengths, len);
        self.mk(K::Array, &[of, len])
    }
    pub fn len_of(&self, len: Ty) -> Option<u64> {
        length_of(self.world, &self.lengths, self.shallow(len))
    }
    pub fn error(&mut self) -> Ty {
        self.plain.error
    }

    pub fn var(&mut self) -> Ty {
        self.new_var(b't')
    }
    pub fn int_var(&mut self) -> Ty {
        self.new_var(b'i')
    }
    pub fn float_var(&mut self) -> Ty {
        self.new_var(b'f')
    }
    pub fn const_var(&mut self) -> Ty {
        self.new_var(b'c')
    }
    /// For a parameter of this kind: `r`, `t` or `c`.
    pub fn var_for(&mut self, kind: u8) -> Ty {
        if kind == b'r' {
            self.plain.erased
        } else {
            self.new_var(kind)
        }
    }
    fn new_var(&mut self, kind: u8) -> Ty {
        let at = self.a.variables();
        if self.toks.len() <= at {
            self.toks.resize(at + 1, 0)
        }
        self.toks[at] = self.tok;
        let var = self.a.var(kind);
        if matches!(kind, b'i' | b'f') {
            self.numbers.push(var)
        }
        var
    }
    /// Variables for these parameters, as a list.
    pub fn vars_for(&mut self, kinds: &[u8]) -> Tys {
        let at = self.lists.len() as u32;
        for &kind in kinds {
            let var = self.var_for(kind);
            self.lists.push(var);
        }
        Tys { at, len: kinds.len() as u32, skip: Tys::LIST }
    }

    /// The same with all that is known put in.
    pub fn resolve_all(&mut self, tys: Tys) -> Tys {
        if !self.list(tys).iter().any(|ty| self.a.ts.has(*ty, flag::VAR)) {
            return tys;
        }
        let at = self.lists.len() as u32;
        for i in 0..tys.len {
            let ty = self.item(tys, i);
            let ty = self.resolve(ty);
            self.lists.push(ty);
        }
        Tys { at, len: tys.len, skip: Tys::LIST }
    }
    /// These arguments, and variables for the parameters that come after them.
    pub fn vars_after(&mut self, known: Tys, kinds: &[u8]) -> Tys {
        if known.len as usize == kinds.len() {
            return known;
        }
        // Making variables adds nothing to the lists.
        let at = self.lists.len() as u32;
        for i in 0..known.len {
            self.lists.push(self.item(known, i))
        }
        for &kind in &kinds[known.len as usize..] {
            let var = self.var_for(kind);
            self.lists.push(var);
        }
        Tys { at, len: kinds.len() as u32, skip: Tys::LIST }
    }

    /// The open variable that a type is; and whether it is known to be an integer.
    pub fn open_var(&self, ty: Ty) -> Option<(u32, bool)> {
        match self.a.ts.k(self.shallow(ty)) {
            K::Var(n) => Some((n, false)),
            K::IntVar(n) => Some((n, true)),
            _ => None,
        }
    }
    /// Nothing at all is known of it, not even that it is a number.
    pub fn is_open(&self, ty: Ty) -> bool {
        matches!(self.a.ts.k(self.shallow(ty)), K::Var(_))
    }
    pub fn is_int(&self, ty: Ty) -> bool {
        matches!(self.a.ts.k(self.shallow(ty)), K::Prim(prim::I8..=prim::USIZE) | K::IntVar(_))
    }
    pub fn is_float(&self, ty: Ty) -> bool {
        matches!(self.a.ts.k(self.shallow(ty)), K::Prim(p) if p > prim::USIZE)
            || matches!(self.a.ts.k(self.shallow(ty)), K::FloatVar(_))
    }

    /// The first open variable in it.
    pub fn first_open(&mut self, ty: Ty) -> Option<u32> {
        let ty = self.resolve(ty);
        let mut all = Vec::new();
        self.a.free(ty, &mut all);
        all.first().copied()
    }
    pub fn has_open(&mut self, ty: Ty) -> bool {
        self.a.ts.has(ty, flag::VAR) && {
            let ty = self.resolve(ty);
            self.a.ts.has(ty, flag::VAR)
        }
    }
    pub fn has_error(&mut self, ty: Ty) -> bool {
        if !self.a.ts.has(ty, flag::VAR | flag::ERR) {
            return false;
        }
        let ty = self.resolve(ty);
        self.a.ts.has(ty, flag::ERR)
    }

    // Trials.

    pub fn start(&mut self) -> Snapshot {
        self.trials += 1;
        self.count += 1;
        Snapshot { mark: self.a.mark(), nevers: self.nevers.len(), numbers: self.numbers.len() }
    }
    pub fn undo(&mut self, to: Snapshot) {
        self.trials -= 1;
        self.a.undo(to.mark);
        self.nevers.truncate(to.nevers);
        self.numbers.truncate(to.numbers);
    }
    pub fn keep(&mut self, _: Snapshot) {
        self.trials -= 1
    }
    /// Is the type there since before the trial, and does it speak of nothing that is new?
    pub fn is_older(&mut self, ty: Ty, than: &Snapshot) -> bool {
        if !self.a.ts.has(ty, flag::VAR) {
            return true;
        }
        let ty = self.resolve(ty);
        let mut all = Vec::new();
        self.a.free(ty, &mut all);
        all.iter().all(|n| (*n as usize) < than.mark.vars)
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
        // Two types that are known, and not the same, are not made so by a trial.
        if !self.a.ts.has(a, flag::VAR | flag::ERR) && !self.a.ts.has(b, flag::VAR | flag::ERR) {
            return false;
        }
        let start = self.start();
        let is = self.a.unify(a, b);
        if is {
            self.keep(start)
        } else {
            self.undo(start)
        }
        is
    }
    /// A `!` came to an open type.
    pub fn mark_never(&mut self, ty: Ty) {
        let ty = self.shallow(ty);
        if self.open_var(ty).is_some() && !self.nevers.contains(&ty) {
            self.nevers.push(ty)
        }
    }

    /// Can a type of a declaration, with parameters, be this one? Quick, and `true` in doubt.
    pub fn fits(&self, pattern: Ty, ty: Ty) -> bool {
        self.a.may_fit(pattern, ty)
    }

    /// Numbers of which nothing was told are `i32` and `f64`; then what only a `!` came to is `!`, or `()` by the
    /// edition.
    pub fn fall_back(&mut self, old_never: bool) {
        let mut numbers = std::mem::take(&mut self.numbers);
        for var in numbers.drain(..) {
            let ty = self.shallow(var);
            match self.a.ts.k(ty) {
                K::IntVar(_) => {
                    self.a.unify(ty, self.world.prims[prim::I32 as usize]);
                }
                K::FloatVar(_) => {
                    self.a.unify(ty, self.world.prims[prim::USIZE as usize + 3]);
                }
                _ => {}
            }
        }
        self.numbers = numbers;
        let mut nevers = std::mem::take(&mut self.nevers);
        for ty in nevers.drain(..) {
            if self.is_open(ty) {
                self.a.unify(ty, if old_never { self.plain.unit } else { self.plain.never });
            }
        }
        self.nevers = nevers;
    }
    pub fn length(&self, n: u64) -> Ty {
        length(self.world, &self.lengths, n)
    }
    pub fn env(&self, env: EnvId) -> &'w traits::env::Env {
        self.world.envs.get(env)
    }
}
