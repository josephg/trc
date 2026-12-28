//! Types of one body and what is known of them. Nothing here can write code or names, so a trial leaves no trace.

use common::types::{IntTy, OwnTypes, Ty, TyKind, Types, Tys};
use common::world::{ScopeId, Space, World};

/// Types that the checker itself speaks of. All are in the tables, as the library names them.
#[derive(Clone, Copy)]
pub struct Plain {
    pub unit: Ty,
    pub bool: Ty,
    pub char: Ty,
    pub str: Ty,
    pub str_ref: Ty,
    pub never: Ty,
    ints: [Ty; 10],
}

/// What a thread prepares once for all bodies.
pub struct Prepared {
    pub plain: Plain,
    /// By type of the tables: it has no parameter and no associated type, so it stays as it is.
    fixed: Vec<bool>,
    pub into_iter: Option<common::world::AdtId>,
    pub iters: [Option<common::world::AdtId>; 2],
}

impl Prepared {
    pub fn new(world: &World) -> Prepared {
        let types = world.types();
        let find = |kind| types.find(kind).expect("the library names it");
        let str = find(TyKind::Str);
        let plain = Plain {
            unit: find(TyKind::Tuple(types.find_list(&[]).expect("the library has `()`"))),
            bool: find(TyKind::Bool),
            char: find(TyKind::Char),
            str,
            str_ref: find(TyKind::Ref { mutable: false, to: str }),
            never: find(TyKind::Never),
            ints: IntTy::ALL.map(|int| find(TyKind::Int(int))),
        };
        // A type comes after its parts.
        let mut fixed: Vec<bool> = Vec::with_capacity(types.len());
        for i in 0..types.len() {
            let is = match types.kind(Ty::new(i)) {
                TyKind::Param(_) | TyKind::Assoc(..) => false,
                TyKind::Tuple(tys) | TyKind::Adt(_, tys) | TyKind::FnDef(_, tys) | TyKind::FnPtr(tys) | TyKind::Dyn(_, tys) => types.list(tys).iter().all(|ty| fixed[ty.index()]),
                TyKind::Array(of, _) | TyKind::Slice(of) | TyKind::Ref { to: of, .. } => fixed[of.index()],
                _ => true,
            };
            fixed.push(is);
        }
        let adt = |name: &str| match world.symbols.find(name).and_then(|name| world.name(ScopeId(0), Space::Types, name)) {
            Some(common::world::Def::Adt(id)) => Some(id),
            _ => None,
        };
        Prepared { plain, fixed, into_iter: adt("IntoIter"), iters: [adt("Iter"), adt("IterMut")] }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    /// `int`: only an integer fits. `never`: a `!` came here, so it is `!` if nothing else is told.
    Open { int: bool, never: bool },
    Is(Ty),
}

#[derive(Clone, Copy)]
pub struct Var {
    pub state: State,
    /// The type that stands for it in the table.
    pub entry: Ty,
    /// The obligations that wait for it: a list in `Solver::waits`, 0 for none.
    pub waits: u32,
    /// The token where it came up.
    pub tok: u32,
}

pub struct Snapshot { log: usize, kinds: usize, lists: usize, vars: usize }

/// The types of one body. It stays with the worker, and is emptied for each body.
#[derive(Default)]
pub struct TypeState {
    pub own: OwnTypes,
    /// By own type: there was a variable in it when it was made.
    open: Vec<bool>,
    pub vars: Vec<Var>,
    /// Variables whose state changed, with the state before.
    pub log: Vec<(u32, State)>,
    pub trials: u32,
    pub tok: u32,
}

impl TypeState {
    pub fn clear(&mut self) {
        // All fields by name: a new one cannot be forgotten.
        let TypeState { own, open, vars, log, trials, tok } = self;
        own.kinds.clear();
        own.lists.clear();
        open.clear();
        vars.clear();
        log.clear();
        (*trials, *tok) = (0, 0);
    }
}

pub struct Infer<'w, 's> {
    table: &'w Types,
    pub prepared: &'w Prepared,
    pub plain: Plain,
    shared: u32,
    shared_lists: u32,
    pub s: &'s mut TypeState,
}

impl<'w, 's> Infer<'w, 's> {
    pub fn new(world: &'w World, prepared: &'w Prepared, s: &'s mut TypeState) -> Self {
        let table = world.types();
        Infer { table, prepared, plain: prepared.plain, shared: table.len() as u32, shared_lists: table.lists_len() as u32, s }
    }

    pub fn is_shared(&self, ty: Ty) -> bool { ty.0 < self.shared }
    /// It has no parameter and no associated type.
    pub fn is_fixed(&self, ty: Ty) -> bool { self.is_shared(ty) && self.prepared.fixed[ty.index()] }

    /// The entry of the table as it stands.
    pub fn raw(&self, ty: Ty) -> TyKind {
        if ty.0 < self.shared { self.table.kind(ty) } else { self.s.own.kinds[(ty.0 - self.shared) as usize] }
    }
    /// The type that this one is known to be, or an open variable.
    pub fn shallow(&self, mut ty: Ty) -> Ty {
        while ty.0 >= self.shared {
            let TyKind::Var(n) = self.s.own.kinds[(ty.0 - self.shared) as usize] else { return ty };
            let var = self.s.vars[n as usize];
            match var.state {
                State::Is(to) => ty = to,
                State::Open { .. } => return var.entry,
            }
        }
        ty
    }
    pub fn kind(&self, ty: Ty) -> TyKind { self.raw(self.shallow(ty)) }
    pub fn list(&self, tys: Tys) -> &[Ty] {
        if tys.len == 0 { return &[] }
        if tys.start < self.shared_lists { self.table.list(tys) } else { &self.s.own.lists[(tys.start - self.shared_lists) as usize..][..tys.len as usize] }
    }
    pub fn item(&self, tys: Tys, i: u32) -> Ty { self.list(tys)[i as usize] }

    pub fn make(&mut self, kind: TyKind) -> Ty {
        let list = |tys: Tys| tys.start < self.shared_lists;
        let may_be_there = match kind {
            TyKind::Tuple(tys) | TyKind::Adt(_, tys) | TyKind::FnDef(_, tys) | TyKind::FnPtr(tys) | TyKind::Dyn(_, tys) | TyKind::Assoc(_, tys) => list(tys),
            TyKind::Array(of, _) | TyKind::Slice(of) | TyKind::Ref { to: of, .. } => self.is_shared(of),
            TyKind::Closure(_) | TyKind::Var(_) => false,
            _ => true,
        };
        if may_be_there && let Some(ty) = self.table.find(kind) { return ty }
        let open = match kind {
            TyKind::Tuple(tys) | TyKind::Adt(_, tys) | TyKind::FnDef(_, tys) | TyKind::FnPtr(tys) | TyKind::Dyn(_, tys) | TyKind::Assoc(_, tys) => !list(tys) && self.list(tys).iter().any(|ty| self.may_be_open(*ty)),
            TyKind::Array(of, _) | TyKind::Slice(of) | TyKind::Ref { to: of, .. } => self.may_be_open(of),
            TyKind::Var(_) => true,
            _ => false,
        };
        self.s.own.kinds.push(kind);
        self.s.open.push(open);
        Ty(self.shared + self.s.own.kinds.len() as u32 - 1)
    }
    pub fn make_list(&mut self, tys: &[Ty]) -> Tys {
        if tys.iter().all(|ty| ty.0 < self.shared) && let Some(found) = self.table.find_list(tys) { return found }
        self.s.own.lists.extend_from_slice(tys);
        Tys { start: self.shared_lists + (self.s.own.lists.len() - tys.len()) as u32, len: tys.len() as u32 }
    }
    pub fn int(&self, int: IntTy) -> Ty { self.plain.ints[int as usize] }
    pub fn make_ref(&mut self, mutable: bool, to: Ty) -> Ty { self.make(TyKind::Ref { mutable, to }) }
    pub fn make_tuple(&mut self, tys: &[Ty]) -> Ty {
        let list = self.make_list(tys);
        self.make(TyKind::Tuple(list))
    }
    pub fn error(&mut self) -> Ty { self.make(TyKind::Error) }

    pub fn var(&mut self) -> Ty { self.new_var(false) }
    pub fn int_var(&mut self) -> Ty { self.new_var(true) }
    fn new_var(&mut self, int: bool) -> Ty {
        let entry = self.make(TyKind::Var(self.s.vars.len() as u32));
        self.s.vars.push(Var { state: State::Open { int, never: false }, entry, waits: 0, tok: self.s.tok });
        entry
    }
    /// So many new variables, as a list.
    pub fn var_list(&mut self, count: usize) -> Tys {
        if count == 0 { return self.make_list(&[]) }
        let vars: Vec<Ty> = (0..count).map(|_| self.var()).collect();
        self.make_list(&vars)
    }

    /// The open variable that a type is; and whether it is known to be an integer.
    pub fn open_var(&self, ty: Ty) -> Option<(u32, bool)> {
        let TyKind::Var(n) = self.kind(ty) else { return None };
        let State::Open { int, .. } = self.s.vars[n as usize].state else { return None };
        Some((n, int))
    }
    /// Nothing at all is known of it, not even that it is an integer.
    pub fn is_open(&self, ty: Ty) -> bool { matches!(self.open_var(ty), Some((_, false))) }
    pub fn is_int(&self, ty: Ty) -> bool { matches!(self.kind(ty), TyKind::Int(_)) || matches!(self.open_var(ty), Some((_, true))) }

    fn may_be_open(&self, ty: Ty) -> bool { ty.0 >= self.shared && self.s.open[(ty.0 - self.shared) as usize] }

    /// The first open variable in it.
    pub fn first_open(&self, ty: Ty) -> Option<u32> {
        let mut found = None;
        self.each_open(ty, &mut |n| { found.get_or_insert(n); });
        found
    }
    pub fn has_open(&self, ty: Ty) -> bool { self.may_be_open(ty) && self.first_open(ty).is_some() }
    pub fn each_open(&self, ty: Ty, f: &mut dyn FnMut(u32)) {
        if !self.may_be_open(ty) { return }
        let ty = self.shallow(ty);
        if let TyKind::Var(n) = self.raw(ty) { return f(n) }
        self.each_part(self.raw(ty), &mut |part| self.each_open(part, f));
    }
    pub fn has_error(&self, ty: Ty) -> bool {
        let kind = self.kind(ty);
        let mut found = kind == TyKind::Error;
        if !found { self.each_part(kind, &mut |part| found |= self.has_error(part)) }
        found
    }
    pub fn each_part(&self, kind: TyKind, f: &mut dyn FnMut(Ty)) {
        match kind {
            TyKind::Tuple(tys) | TyKind::Adt(_, tys) | TyKind::FnDef(_, tys) | TyKind::FnPtr(tys) | TyKind::Dyn(_, tys) | TyKind::Assoc(_, tys) => {
                for ty in self.list(tys) { f(*ty) }
            }
            TyKind::Array(of, _) | TyKind::Slice(of) | TyKind::Ref { to: of, .. } => f(of),
            _ => {}
        }
    }

    // Trials.

    pub fn start(&mut self) -> Snapshot {
        self.s.trials += 1;
        Snapshot { log: self.s.log.len(), kinds: self.s.own.kinds.len(), lists: self.s.own.lists.len(), vars: self.s.vars.len() }
    }
    pub fn undo(&mut self, to: Snapshot) {
        self.s.trials -= 1;
        while self.s.log.len() > to.log {
            let (n, state) = self.s.log.pop().expect("longer");
            self.s.vars[n as usize].state = state;
        }
        self.s.own.kinds.truncate(to.kinds);
        self.s.open.truncate(to.kinds);
        self.s.own.lists.truncate(to.lists);
        self.s.vars.truncate(to.vars);
    }
    pub fn keep(&mut self, _: Snapshot) { self.s.trials -= 1 }
    /// Was a variable bound in the trial?
    pub fn log_since(&self, than: &Snapshot) -> bool { self.s.log.len() > than.log }
    /// Is the type there since before the trial?
    pub fn is_older(&self, ty: Ty, than: &Snapshot) -> bool { ty.0 < self.shared + than.kinds as u32 }

    fn set(&mut self, n: u32, state: State) {
        self.s.log.push((n, self.s.vars[n as usize].state));
        self.s.vars[n as usize].state = state;
    }

    /// Makes two types one. After `false`, parts may be bound: use a trial if that matters.
    pub fn unify(&mut self, a: Ty, b: Ty) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b { return true }
        let (ka, kb) = (self.raw(a), self.raw(b));
        match (ka, kb) {
            (TyKind::Var(x), TyKind::Var(y)) => {
                // The younger one points to the older one, so that chains stay short.
                let (x, y) = (x.max(y), x.min(y));
                let (State::Open { int: i, never: n }, State::Open { int: j, never: m }) = (self.s.vars[x as usize].state, self.s.vars[y as usize].state) else { unreachable!("both are open") };
                if (i || j, n || m) != (j, m) { self.set(y, State::Open { int: i || j, never: n || m }) }
                self.set(x, State::Is(self.s.vars[y as usize].entry));
                true
            }
            (TyKind::Var(x), _) => self.bind(x, b, kb),
            (_, TyKind::Var(y)) => self.bind(y, a, ka),
            (TyKind::Error, _) | (_, TyKind::Error) => true,
            (TyKind::Tuple(x), TyKind::Tuple(y)) | (TyKind::FnPtr(x), TyKind::FnPtr(y)) => self.unify_lists(x, y),
            (TyKind::Adt(p, x), TyKind::Adt(q, y)) => p == q && self.unify_lists(x, y),
            (TyKind::FnDef(p, x), TyKind::FnDef(q, y)) => p == q && self.unify_lists(x, y),
            (TyKind::Dyn(p, x), TyKind::Dyn(q, y)) => p == q && self.unify_lists(x, y),
            (TyKind::Assoc(p, x), TyKind::Assoc(q, y)) => p == q && self.unify_lists(x, y),
            (TyKind::Array(x, n), TyKind::Array(y, m)) => n == m && self.unify(x, y),
            (TyKind::Slice(x), TyKind::Slice(y)) => self.unify(x, y),
            (TyKind::Ref { mutable: p, to: x }, TyKind::Ref { mutable: q, to: y }) => p == q && self.unify(x, y),
            (x, y) => x == y,
        }
    }
    pub fn unify_lists(&mut self, a: Tys, b: Tys) -> bool {
        a.len == b.len && (a == b || (0..a.len).all(|i| self.unify(self.item(a, i), self.item(b, i))))
    }
    fn bind(&mut self, n: u32, ty: Ty, kind: TyKind) -> bool {
        let State::Open { int, .. } = self.s.vars[n as usize].state else { unreachable!("it is open") };
        if int && !matches!(kind, TyKind::Int(_) | TyKind::Error) { return false }
        let mut within = false;
        self.each_open(ty, &mut |v| within |= v == n);
        if within { return false }
        self.set(n, State::Is(ty));
        true
    }
    /// In a trial of its own.
    pub fn try_unify(&mut self, a: Ty, b: Ty) -> bool {
        let start = self.start();
        let is = self.unify(a, b);
        if is { self.keep(start) } else { self.undo(start) }
        is
    }
    /// A `!` came to an open type.
    pub fn mark_never(&mut self, ty: Ty) {
        if let Some((n, int)) = self.open_var(ty) && self.s.vars[n as usize].state != (State::Open { int, never: true }) { self.set(n, State::Open { int, never: true }) }
    }

    /// Can a type that the tables name, with parameters, be this one? Quick, and `true` in doubt.
    pub fn fits(&self, pattern: Ty, ty: Ty) -> bool {
        let ty = self.shallow(ty);
        if pattern == ty { return true }
        let lists = |a: Tys, b: Tys| a.len == b.len && self.table.list(a).iter().zip(self.list(b)).all(|(a, b)| self.fits(*a, *b));
        match (self.table.kind(pattern), self.raw(ty)) {
            (TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Error, _) | (_, TyKind::Error) => true,
            (kind, TyKind::Var(n)) => matches!(self.s.vars[n as usize].state, State::Open { int: false, .. }) || matches!(kind, TyKind::Int(_)),
            (TyKind::Tuple(x), TyKind::Tuple(y)) | (TyKind::FnPtr(x), TyKind::FnPtr(y)) => lists(x, y),
            (TyKind::Adt(p, x), TyKind::Adt(q, y)) => p == q && lists(x, y),
            (TyKind::Dyn(p, x), TyKind::Dyn(q, y)) => p == q && lists(x, y),
            (TyKind::Array(x, n), TyKind::Array(y, m)) => n == m && self.fits(x, y),
            (TyKind::Slice(x), TyKind::Slice(y)) => self.fits(x, y),
            (TyKind::Ref { mutable: p, to: x }, TyKind::Ref { mutable: q, to: y }) => p == q && self.fits(x, y),
            (x, y) => x == y,
        }
    }
}
