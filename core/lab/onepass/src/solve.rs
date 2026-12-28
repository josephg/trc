//! What must hold (`T: Trait`, `<T as Trait>::Name == U`), what waits for a type to be told, and what follows.

use crate::asked::Asked;
use crate::infer::{Infer, Prepared, Snapshot, State, TypeState};
use common::code::ClosureKind;
use common::types::{AssocId, Ty, TyKind, Tys};
use common::world::{AdtId, Bound, ConstId, FnId, Func, ImplId, Question, TraitId, World};
use rustc_hash::FxHashMap;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum What {
    /// Arguments with `Self` first.
    Trait(TraitId, Tys),
    Assoc(AssocId, Tys, Ty),
}

#[derive(Clone, Copy, PartialEq)]
enum Stage { Queued, Waits, Done }

pub struct Ob {
    pub what: What,
    pub tok: u32,
    /// The callee that wants to know the impl.
    callee: Option<u32>,
    stage: Stage,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pick { No, Maybe, Env, Lang, Impl(ImplId, Tys) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tri { No, Maybe, Yes }

pub enum Proj { No, Wait, Is(Ty) }

pub struct ClosureSig {
    /// A tuple.
    pub params: Ty,
    pub ret: Ty,
    /// Known from the start if a bound asked for one, else at the end.
    pub kind: Option<ClosureKind>,
    /// It names a variable of the function around it.
    pub mentions: bool,
    /// Its place in the text.
    pub tok: u32,
    /// The types of what it holds, once known.
    pub holds: Option<Vec<Ty>>,
}

pub struct Trial { types: Snapshot, fresh: usize }

/// What must hold in one body. It stays with the worker, and is emptied for each body.
#[derive(Default)]
pub struct SolveState {
    pub asked: Asked,
    pub obs: Vec<Ob>,
    queue: BinaryHeap<Reverse<u32>>,
    /// The first list is always empty: it is that of variables without one.
    waits: Vec<Vec<u32>>,
    /// What came up while a type or impl was looked at, and is not registered yet.
    pub fresh: Vec<What>,
    pub closures: Vec<ClosureSig>,
    /// A closure that has to be of this kind, by the token that says so.
    pub kinds: Vec<(u32, ClosureKind, u32)>,
    pub errors: Vec<(u16, u32)>,
    /// Impls that were found for callees.
    pub by: Vec<(u32, ImplId)>,
    depth: u32,
    copies: FxHashMap<Ty, Tri>,
    drops: FxHashMap<Ty, Tri>,
    /// Obligations that were looked at again because a variable was bound.
    pub woken: u32,
}

impl SolveState {
    pub fn clear(&mut self) {
        let SolveState { asked, obs, queue, waits, fresh, closures, kinds, errors, by, depth, copies, drops, woken } = self;
        asked.clear();
        obs.clear();
        queue.clear();
        waits.clear();
        waits.push(Vec::new());
        fresh.clear();
        closures.clear();
        kinds.clear();
        errors.clear();
        by.clear();
        copies.clear();
        drops.clear();
        (*depth, *woken) = (0, 0);
    }
}

pub struct Solver<'w, 's> {
    pub ty: Infer<'w, 's>,
    pub world: &'w World,
    /// What the body may rely on for its own parameters.
    pub bounds: &'w [Bound],
    pub s: &'s mut SolveState,
}

impl<'w, 's> Solver<'w, 's> {
    pub fn new(world: &'w World, prepared: &'w Prepared, types: &'s mut TypeState, s: &'s mut SolveState) -> Self {
        Solver { ty: Infer::new(world, prepared, types), world, bounds: &[], s }
    }

    // Questions to the tables, each noted.

    #[inline]
    pub fn ask(&mut self, question: Question) {
        self.s.asked.note(question)
    }
    pub fn func(&mut self, id: FnId) -> &'w Func {
        self.ask(Question::Fn(id));
        self.world.func(id)
    }
    pub fn adt(&mut self, id: AdtId) -> &'w common::world::Adt {
        self.ask(Question::Adt(id));
        self.world.adt(id)
    }
    pub fn trait_(&mut self, id: TraitId) -> &'w common::world::Trait {
        self.ask(Question::Trait(id));
        self.world.trait_(id)
    }
    pub fn impl_(&mut self, id: ImplId) -> &'w common::world::Impl {
        self.ask(Question::Impl(id));
        self.world.impl_(id)
    }
    pub fn const_(&mut self, id: ConstId) -> &'w common::world::Const {
        self.ask(Question::Const(id));
        self.world.const_(id)
    }

    pub fn error(&mut self, code: u16, tok: u32) {
        if !self.s.errors.contains(&(code, tok)) { self.s.errors.push((code, tok)) }
    }

    pub fn trial(&mut self) -> Trial { Trial { types: self.ty.start(), fresh: self.s.fresh.len() } }
    pub fn undo(&mut self, trial: Trial) {
        self.s.fresh.truncate(trial.fresh);
        self.ty.undo(trial.types);
    }
    pub fn keep(&mut self, trial: Trial) { self.ty.keep(trial.types) }
    pub fn is_older(&self, ty: Ty, than: &Trial) -> bool { self.ty.is_older(ty, &than.types) }

    // Types of the tables with arguments for their parameters.

    pub fn inst(&mut self, ty: Ty, args: Tys) -> Ty {
        if self.ty.is_fixed(ty) { return ty }
        let kind = match self.ty.raw(ty) {
            TyKind::Param(n) => return self.ty.item(args, n),
            TyKind::Assoc(assoc, tys) => {
                let tys = self.inst_list(tys, args);
                return self.norm(assoc, tys);
            }
            TyKind::Tuple(tys) => TyKind::Tuple(self.inst_list(tys, args)),
            TyKind::Adt(adt, tys) => TyKind::Adt(adt, self.inst_list(tys, args)),
            TyKind::FnDef(f, tys) => TyKind::FnDef(f, self.inst_list(tys, args)),
            TyKind::FnPtr(tys) => TyKind::FnPtr(self.inst_list(tys, args)),
            TyKind::Dyn(of, tys) => TyKind::Dyn(of, self.inst_list(tys, args)),
            TyKind::Array(of, len) => TyKind::Array(self.inst(of, args), len),
            TyKind::Slice(of) => TyKind::Slice(self.inst(of, args)),
            TyKind::Ref { mutable, to } => TyKind::Ref { mutable, to: self.inst(to, args) },
            kind => kind,
        };
        self.ty.make(kind)
    }
    pub fn inst_list(&mut self, tys: Tys, args: Tys) -> Tys {
        match tys.len {
            0 => tys,
            1 => {
                let one = self.inst(self.ty.item(tys, 0), args);
                self.ty.make_list(&[one])
            }
            _ => {
                let new: Vec<Ty> = (0..tys.len).map(|i| self.inst(self.ty.item(tys, i), args)).collect();
                self.ty.make_list(&new)
            }
        }
    }

    /// `<args[0] as Trait<..>>::Name`, or a variable for it that waits.
    pub fn norm(&mut self, assoc: AssocId, args: Tys) -> Ty {
        match self.project(assoc, args) {
            Proj::Is(ty) => ty,
            Proj::Wait => {
                let ty = self.ty.var();
                self.s.fresh.push(What::Assoc(assoc, args, ty));
                ty
            }
            Proj::No => {
                self.s.fresh.push(What::Trait(self.world.assoc(assoc).0, args));
                self.ty.error()
            }
        }
    }

    // Obligations.

    pub fn register(&mut self, what: What, tok: u32, callee: Option<u32>) {
        let n = self.s.obs.len() as u32;
        self.s.obs.push(Ob { what, tok, callee, stage: Stage::Queued });
        let (What::Trait(_, args) | What::Assoc(_, args, _)) = what;
        match self.ty.open_var(self.ty.item(args, 0)) {
            // Nothing can be said of it yet; and a closure that comes for the variable looks for it there.
            Some((var, false)) => {
                self.s.obs[n as usize].stage = Stage::Waits;
                self.wait_on(var, n);
            }
            _ => self.s.queue.push(Reverse(n)),
        }
    }
    /// Registers what came up since.
    pub fn flush(&mut self, tok: u32) {
        for i in 0..self.s.fresh.len() { self.register(self.s.fresh[i], tok, None) }
        self.s.fresh.clear();
    }

    fn wait_on(&mut self, var: u32, ob: u32) {
        let list = &mut self.ty.s.vars[var as usize].waits;
        if *list == 0 {
            *list = self.s.waits.len() as u32;
            self.s.waits.push(Vec::new());
        }
        self.s.waits[*list as usize].push(ob);
    }

    /// The obligations that wait for this open variable.
    pub fn waiting(&mut self, var: u32) -> Vec<What> {
        self.wake();
        let list = self.ty.s.vars[var as usize].waits;
        self.s.waits[list as usize].iter().filter(|n| self.s.obs[**n as usize].stage != Stage::Done).map(|n| self.s.obs[*n as usize].what).collect()
    }

    /// Goes through the variables that were bound since the last time.
    fn wake(&mut self) {
        debug_assert_eq!(self.ty.s.trials, 0);
        let mut i = 0;
        while i < self.ty.s.log.len() {
            let (var, before) = self.ty.s.log[i];
            i += 1;
            let list = self.ty.s.vars[var as usize].waits;
            if list == 0 { continue }
            let root = self.ty.open_var(self.ty.s.vars[var as usize].entry);
            match (root, before) {
                (Some((root, int)), State::Open { int: was, .. }) => {
                    if int && !was { self.queue_all(list) }
                    if root == var { continue }
                    // The two are one now: their lists too, the shorter one to the longer.
                    self.ty.s.vars[var as usize].waits = 0;
                    let other = self.ty.s.vars[root as usize].waits;
                    if other == 0 {
                        self.ty.s.vars[root as usize].waits = list;
                        continue;
                    }
                    if int && !was { self.queue_all(other) }
                    let (long, short) = if self.s.waits[other as usize].len() >= self.s.waits[list as usize].len() { (other, list) } else { (list, other) };
                    let moved = std::mem::take(&mut self.s.waits[short as usize]);
                    self.s.waits[long as usize].extend(moved);
                    self.ty.s.vars[root as usize].waits = long;
                }
                _ => {
                    self.queue_all(list);
                    self.s.waits[list as usize].clear();
                }
            }
        }
        self.ty.s.log.clear();
    }
    fn queue_all(&mut self, list: u32) {
        for &n in &self.s.waits[list as usize] {
            let ob = &mut self.s.obs[n as usize];
            if ob.stage == Stage::Waits {
                ob.stage = Stage::Queued;
                self.s.queue.push(Reverse(n));
                self.s.woken += 1;
            }
        }
    }

    /// Was something bound or asked for since the last `settle`? If not, no type can be known better than then.
    #[inline]
    pub fn has_news(&self) -> bool { !self.ty.s.log.is_empty() || !self.s.queue.is_empty() }
    /// Looks at all that is new or was woken, until nothing more follows. rustc: `select_obligations_where_possible`.
    pub fn settle(&mut self) {
        loop {
            self.wake();
            let Some(Reverse(n)) = self.s.queue.pop() else { return };
            let Ob { what, tok, callee, .. } = self.s.obs[n as usize];
            self.ty.s.tok = tok;
            let first = self.s.fresh.len();
            let done = match what {
                What::Trait(of, args) => match self.select(of, args) {
                    Pick::Maybe => false,
                    Pick::No => {
                        self.s.fresh.truncate(first);
                        self.error(277, tok);
                        true
                    }
                    pick => {
                        if let (Some(callee), Pick::Impl(id, _)) = (callee, pick) { self.s.by.push((callee, id)) }
                        true
                    }
                },
                What::Assoc(assoc, args, ty) => match self.project(assoc, args) {
                    Proj::Wait => false,
                    Proj::No => {
                        self.s.fresh.truncate(first);
                        self.error(277, tok);
                        let error = self.ty.error();
                        self.ty.unify(ty, error);
                        true
                    }
                    Proj::Is(is) => {
                        if !self.ty.unify(ty, is) { self.error(271, tok) }
                        true
                    }
                },
            };
            if done {
                self.s.obs[n as usize].stage = Stage::Done;
                for i in first..self.s.fresh.len() { self.register(self.s.fresh[i], tok, None) }
                self.s.fresh.truncate(first);
            } else {
                self.s.fresh.truncate(first);
                // BACK: what cannot be decided waits for the types that it needs.
                self.s.obs[n as usize].stage = Stage::Waits;
                let mut vars = Vec::new();
                let (What::Trait(_, args) | What::Assoc(_, args, _)) = what;
                for i in 0..args.len { self.ty.each_open(self.ty.item(args, i), &mut |var| if !vars.contains(&var) { vars.push(var) }) }
                for var in vars { self.wait_on(var, n) }
            }
        }
    }

    /// All that still waits.
    pub fn left(&self) -> impl Iterator<Item = &Ob> { self.s.obs.iter().filter(|ob| ob.stage != Stage::Done) }
    /// Looks at everything again, when closures became known.
    pub fn queue_left(&mut self) {
        for (n, ob) in self.s.obs.iter_mut().enumerate() {
            if ob.stage == Stage::Waits {
                ob.stage = Stage::Queued;
                self.s.queue.push(Reverse(n as u32));
            }
        }
    }

    // Which impl.

    /// Finds what makes `args[0]: Trait<args[1..]>` true, and binds what follows from it. What it needs in turn is in `fresh`.
    pub fn select(&mut self, of: TraitId, args: Tys) -> Pick {
        let self_ty = self.ty.shallow(self.ty.item(args, 0));
        if self.ty.is_open(self_ty) { return Pick::Maybe }
        if (0..args.len).any(|i| self.ty.kind(self.ty.item(args, i)) == TyKind::Error) { return Pick::Lang }
        match self.by_env(of, args) {
            Pick::No => {}
            pick => return pick,
        }
        match self.by_language(of, args, self_ty) {
            Pick::No => {}
            pick => return pick,
        }
        self.by_impls(of, args, self_ty)
    }

    fn by_env(&mut self, of: TraitId, args: Tys) -> Pick {
        let mut found = None;
        for (i, bound) in self.bounds.iter().enumerate() {
            let Bound::Trait(is, tys) = *bound else { continue };
            if is != of { continue }
            let trial = self.trial();
            let fits = self.ty.unify_lists(tys, args);
            let exact = fits && !self.ty.log_since(&trial.types);
            self.undo(trial);
            if exact { return Pick::Env }
            if fits {
                if found.is_some() { return Pick::Maybe }
                found = Some(i);
            }
        }
        match found {
            Some(i) => {
                let Bound::Trait(_, tys) = self.bounds[i] else { unreachable!("it was one") };
                self.ty.unify_lists(tys, args);
                Pick::Env
            }
            None => Pick::No,
        }
    }

    /// What the language gives without a text. `No`: nothing, so impls count.
    fn by_language(&mut self, of: TraitId, args: Tys, self_ty: Ty) -> Pick {
        let lang = &self.world.lang;
        let kind = self.ty.raw(self_ty);
        if of == lang.copy || of == lang.clone {
            return match kind {
                TyKind::Ref { mutable: false, .. } | TyKind::Never | TyKind::FnDef(..) | TyKind::FnPtr(_) => Pick::Lang,
                TyKind::Tuple(tys) => {
                    for i in 0..tys.len { self.need_one(of, self.ty.item(tys, i)) }
                    Pick::Lang
                }
                TyKind::Array(ty, _) => {
                    self.need_one(of, ty);
                    Pick::Lang
                }
                TyKind::Closure(id) => {
                    let Some(holds) = self.s.closures[id.index()].holds.clone() else { return Pick::Maybe };
                    for ty in holds { self.need_one(of, ty) }
                    Pick::Lang
                }
                _ => Pick::No,
            };
        }
        let wanted = if of == lang.fn_ { ClosureKind::Fn } else if of == lang.fn_mut { ClosureKind::FnMut } else if of == lang.fn_once { ClosureKind::FnOnce } else {
            let TyKind::Dyn(is, tys) = kind else { return Pick::No };
            if is == of {
                let rest: Vec<Ty> = (1..args.len).map(|i| self.ty.item(args, i)).collect();
                let rest = self.ty.make_list(&rest);
                return if self.ty.unify_lists(tys, rest) { Pick::Lang } else { Pick::No };
            }
            let own = self.dyn_args(self_ty, tys);
            for bound in &self.trait_(is).supers {
                let Bound::Trait(sup, tys) = *bound else { continue };
                if sup != of { continue }
                let tys = self.inst_list(tys, own);
                return if self.ty.unify_lists(tys, args) { Pick::Lang } else { Pick::No };
            }
            return Pick::No;
        };
        let given = self.ty.item(args, 1);
        let params = match kind {
            TyKind::Closure(id) => {
                let sig = &self.s.closures[id.index()];
                let params = sig.params;
                if sig.kind.is_some_and(|kind| kind as u8 > wanted as u8) { return Pick::No }
                // BACK: the kind of a closure is known at the end.
                if sig.kind.is_none() && self.ty.s.trials == 0 { self.s.kinds.push((id.0, wanted, self.ty.s.tok)) }
                params
            }
            TyKind::FnDef(id, tys) => {
                let params: Vec<Ty> = self.func(id).params.iter().map(|param| self.inst(param.ty, tys)).collect();
                self.ty.make_tuple(&params)
            }
            TyKind::FnPtr(tys) => {
                let params: Vec<Ty> = (0..tys.len - 1).map(|i| self.ty.item(tys, i)).collect();
                self.ty.make_tuple(&params)
            }
            TyKind::Ref { mutable, to } => {
                if mutable && wanted == ClosureKind::Fn { return Pick::No }
                let of = if mutable { self.world.lang.fn_mut } else { self.world.lang.fn_ };
                let tys = self.ty.make_list(&[to, given]);
                self.s.fresh.push(What::Trait(of, tys));
                return Pick::Lang;
            }
            _ => return Pick::No,
        };
        if self.ty.unify(params, given) { Pick::Lang } else { Pick::No }
    }
    fn need_one(&mut self, of: TraitId, ty: Ty) {
        let args = self.ty.make_list(&[ty]);
        self.s.fresh.push(What::Trait(of, args));
    }
    pub fn dyn_args(&mut self, self_ty: Ty, rest: Tys) -> Tys {
        let all: Vec<Ty> = std::iter::once(self_ty).chain(self.ty.list(rest).iter().copied()).collect();
        self.ty.make_list(&all)
    }

    fn by_impls(&mut self, of: TraitId, args: Tys, self_ty: Ty) -> Pick {
        let head = self.world.head(self.ty.raw(self_ty));
        self.ask(Question::Impls(of, head));
        let fits = |this: &Self, id: ImplId| {
            let (_, header) = this.world.impl_(id).of.expect("an impl of a trait");
            this.ty.list(header).iter().zip(this.ty.list(args)).all(|(pattern, ty)| this.ty.fits(*pattern, *ty))
        };
        let ids = self.world.impls(of, head);
        let mut one = None;
        let mut more = false;
        for &id in ids {
            if fits(self, id) { if one.is_some() { more = true; break } one = Some(id) }
        }
        let Some(id) = one else { return Pick::No };
        if !more { return self.match_impl(id, args).map_or(Pick::No, |tys| Pick::Impl(id, tys)) }
        // Several headers fit: those count whose own needs can be met.
        let mut found = None;
        for &id in ids {
            if !fits(self, id) { continue }
            let trial = self.trial();
            let first = self.s.fresh.len();
            let may = self.match_impl(id, args).is_some() && self.eval(first) != Tri::No;
            self.undo(trial);
            if may {
                if found.is_some() { return Pick::Maybe }
                found = Some(id);
            }
        }
        match found {
            None => Pick::No,
            Some(id) => self.match_impl(id, args).map_or(Pick::No, |tys| Pick::Impl(id, tys)),
        }
    }

    /// Binds the header of an impl to `args`; its bounds go to `fresh`. The result: what its parameters are.
    fn match_impl(&mut self, id: ImplId, args: Tys) -> Option<Tys> {
        let item = self.impl_(id);
        let trial = self.trial();
        let own = self.ty.var_list(item.generics.names.len());
        let header = self.inst_list(item.of.expect("an impl of a trait").1, own);
        if !self.ty.unify_lists(header, args) {
            self.undo(trial);
            return None;
        }
        self.keep(trial);
        self.need(&item.generics.bounds, own);
        Some(own)
    }
    /// Puts what bounds say of these arguments into `fresh`.
    pub fn need(&mut self, bounds: &'w [Bound], args: Tys) {
        for bound in bounds {
            let what = match *bound {
                Bound::Trait(of, tys) => What::Trait(of, self.inst_list(tys, args)),
                Bound::Assoc(assoc, tys, ty) => {
                    let tys = self.inst_list(tys, args);
                    What::Assoc(assoc, tys, self.inst(ty, args))
                }
            };
            self.s.fresh.push(what);
        }
    }

    /// Can all that is in `fresh` from `first` on hold? Only within a trial.
    pub fn eval(&mut self, first: usize) -> Tri {
        if self.s.depth > 8 { return Tri::Maybe }
        self.s.depth += 1;
        let result = self.eval_all(first);
        self.s.depth -= 1;
        result
    }
    fn eval_all(&mut self, first: usize) -> Tri {
        let mut open = Vec::new();
        let mut next = first;
        loop {
            // First what is new, then once more what was not decided, as long as that helps.
            while next < self.s.fresh.len() {
                if next - first > 200 { return Tri::Maybe }
                match self.eval_one(self.s.fresh[next]) {
                    Tri::No => return Tri::No,
                    Tri::Maybe => open.push(self.s.fresh[next]),
                    Tri::Yes => {}
                }
                next += 1;
            }
            let before = open.len();
            for what in std::mem::take(&mut open) {
                match self.eval_one(what) {
                    Tri::No => return Tri::No,
                    Tri::Maybe => open.push(what),
                    Tri::Yes => {}
                }
            }
            if open.len() == before && next == self.s.fresh.len() { return if open.is_empty() { Tri::Yes } else { Tri::Maybe } }
        }
    }
    fn eval_one(&mut self, what: What) -> Tri {
        let first = self.s.fresh.len();
        let result = match what {
            What::Trait(of, args) => match self.select(of, args) {
                Pick::No => Tri::No,
                Pick::Maybe => Tri::Maybe,
                _ => Tri::Yes,
            },
            What::Assoc(assoc, args, ty) => match self.project(assoc, args) {
                Proj::No => Tri::No,
                Proj::Wait => Tri::Maybe,
                Proj::Is(is) => if self.ty.unify(ty, is) { Tri::Yes } else { Tri::No },
            },
        };
        if result != Tri::Yes { self.s.fresh.truncate(first) }
        result
    }
    /// Does it hold? Leaves no trace.
    pub fn holds(&mut self, of: TraitId, args: Tys) -> Tri {
        let trial = self.trial();
        let first = self.s.fresh.len();
        self.s.fresh.push(What::Trait(of, args));
        let result = self.eval(first);
        self.undo(trial);
        result
    }

    pub fn project(&mut self, assoc: AssocId, args: Tys) -> Proj {
        let self_ty = self.ty.shallow(self.ty.item(args, 0));
        if self.ty.is_open(self_ty) { return Proj::Wait }
        let kind = self.ty.raw(self_ty);
        if kind == TyKind::Error { return Proj::Is(self_ty) }
        for bound in self.bounds {
            let Bound::Assoc(is, tys, ty) = *bound else { continue };
            if is != assoc { continue }
            let trial = self.trial();
            if self.ty.unify_lists(tys, args) {
                self.keep(trial);
                // What the bound says may itself be a name that another bound explains.
                if let TyKind::Assoc(next, tys) = self.ty.raw(ty) && (next, tys) != (assoc, args) && self.s.depth < 8 {
                    self.s.depth += 1;
                    let further = self.project(next, tys);
                    self.s.depth -= 1;
                    if let Proj::Is(ty) = further { return Proj::Is(ty) }
                }
                return Proj::Is(ty);
            }
            self.undo(trial);
        }
        let (of, _) = self.world.assoc(assoc);
        if of == self.world.lang.fn_once {
            let given = self.ty.item(args, 1);
            match kind {
                TyKind::Closure(id) => {
                    let (params, ret) = (self.s.closures[id.index()].params, self.s.closures[id.index()].ret);
                    return if self.ty.unify(params, given) { Proj::Is(ret) } else { Proj::No };
                }
                TyKind::FnDef(id, tys) => {
                    if self.by_language(of, args, self_ty) != Pick::Lang { return Proj::No }
                    let ret = self.func(id).ret;
                    return Proj::Is(self.inst(ret, tys));
                }
                TyKind::FnPtr(tys) => {
                    if self.by_language(of, args, self_ty) != Pick::Lang { return Proj::No }
                    return Proj::Is(self.ty.item(tys, tys.len - 1));
                }
                TyKind::Ref { to, .. } => {
                    let args = self.ty.make_list(&[to, given]);
                    return self.project(assoc, args);
                }
                _ => {}
            }
        }
        match self.select(of, args) {
            Pick::No => Proj::No,
            Pick::Maybe => Proj::Wait,
            Pick::Impl(id, own) => match self.impl_(id).assocs.iter().find(|(is, _)| *is == assoc) {
                Some((_, ty)) => Proj::Is(self.inst(*ty, own)),
                None => Proj::No,
            },
            Pick::Env | Pick::Lang => Proj::Is(self.ty.make(TyKind::Assoc(assoc, args))),
        }
    }

    // What is asked often of one type.

    pub fn is_copy(&mut self, ty: Ty) -> Tri {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            TyKind::Bool | TyKind::Char | TyKind::Never | TyKind::Int(_) | TyKind::FnDef(..) | TyKind::FnPtr(_) | TyKind::Error => Tri::Yes,
            TyKind::Ref { mutable, .. } => if mutable { Tri::No } else { Tri::Yes },
            TyKind::Var(_) => if self.ty.is_open(ty) { Tri::Maybe } else { Tri::Yes },
            TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(..) => Tri::No,
            TyKind::Tuple(tys) if tys.len == 0 => Tri::Yes,
            _ => {
                let fixed = self.ty.is_fixed(ty);
                if fixed && let Some(known) = self.s.copies.get(&ty) { return *known }
                let args = self.ty.make_list(&[ty]);
                let is = self.holds(self.world.lang.copy, args);
                if fixed { self.s.copies.insert(ty, is); }
                is
            }
        }
    }

    /// Is there something to do when a value of this type is dropped?
    pub fn drops(&mut self, ty: Ty) -> Tri {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            TyKind::Var(_) => if self.ty.is_open(ty) { Tri::Maybe } else { Tri::No },
            TyKind::Dyn(..) => Tri::Yes,
            TyKind::Param(_) | TyKind::Assoc(..) => if self.is_copy(ty) == Tri::Yes { Tri::No } else { Tri::Yes },
            TyKind::Tuple(tys) => self.any_drops((0..tys.len).map(|i| self.ty.item(tys, i)).collect()),
            TyKind::Array(of, _) | TyKind::Slice(of) => self.drops(of),
            TyKind::Closure(id) => match self.s.closures[id.index()].holds.clone() {
                Some(holds) => self.any_drops(holds),
                None => if self.s.closures[id.index()].mentions { Tri::Maybe } else { Tri::No },
            },
            TyKind::Adt(adt, tys) => {
                let lang = &self.world.lang;
                if adt == lang.box_ || adt == lang.vec || adt == lang.string || Some(adt) == self.ty.prepared.into_iter { return Tri::Yes }
                if self.ty.prepared.iters.contains(&Some(adt)) { return Tri::No }
                let shared = self.ty.is_shared(ty);
                if shared && let Some(known) = self.s.drops.get(&ty) { return *known }
                let is = if self.has_drop(adt) { Tri::Yes } else {
                    let item = self.adt(adt);
                    let mut parts = Vec::new();
                    // What fields wait for is of no interest here: a variable drops, perhaps.
                    let first = self.s.fresh.len();
                    for field in item.variants.iter().flat_map(|v| &v.fields) { parts.push(self.inst(field.ty, tys)) }
                    self.s.fresh.truncate(first);
                    self.any_drops(parts)
                };
                if shared { self.s.drops.insert(ty, is); }
                is
            }
            _ => Tri::No,
        }
    }
    fn any_drops(&mut self, tys: Vec<Ty>) -> Tri {
        let mut is = Tri::No;
        for ty in tys {
            match self.drops(ty) {
                Tri::Yes => return Tri::Yes,
                Tri::Maybe => is = Tri::Maybe,
                Tri::No => {}
            }
        }
        is
    }
    /// It has an `impl Drop` itself.
    pub fn has_drop(&mut self, adt: AdtId) -> bool {
        let head = Some(common::world::Head::Adt(adt));
        self.ask(Question::Impls(self.world.lang.drop, head));
        !self.world.impls(self.world.lang.drop, head).is_empty()
    }
}
