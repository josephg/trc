//! The door between a body and everything outside of it: the tables, each question to them noted once, and the solver.
//! What must hold waits in the solver's `Open`; here is only what the checker knows of it: the token, and which callee
//! wants to know the impl.

use crate::code::{CalleeId, ClosureId, ClosureKind};
use crate::coerce::{Candidate, Step};
use crate::door::{Door, Noted};
use crate::infer::{Infer, Snapshot};
use crate::items::*;
use crate::problem::Wrong;
use crate::types::{AssocId, Ty, TyKind, Tys, D};
use rustc_hash::FxHashMap;
use std::sync::atomic::Ordering::Relaxed;
use traits::env::EnvId;
use traits::open::Open;
use traits::solve::{Asker, Cand};
use traits::table::V;
use traits::term::{flag, K};
use traits::world::Sch;

/// Two bits each in `Node::marks`, behind the solver's own.
const DROPS: u8 = 4;
const COPIES: u8 = 6;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tri {
    No,
    Maybe,
    Yes,
}
impl Tri {
    fn of(v: V) -> Tri {
        match v {
            V::Yes => Tri::Yes,
            V::No => Tri::No,
            V::Maybe | V::Deep => Tri::Maybe,
        }
    }
}

pub struct ClosureSig {
    pub d: D,
    /// The type itself: its arguments end with the kind, the signature and what it holds, all variables at first.
    pub ty: Ty,
    pub kind_var: Ty,
    pub sig_var: Ty,
    pub holds_var: Ty,
    /// A tuple, with the lifetimes of the signature's own `for` erased.
    pub params: Ty,
    pub ret: Ty,
    /// Known from the start if a bound asked for one, else at the end.
    pub kind: Option<ClosureKind>,
    /// It names a variable of the function around it.
    pub mentions: bool,
    /// Its place in the text.
    pub tok: u32,
}

pub struct Trial {
    types: Snapshot,
    fresh: usize,
}

/// What must hold, but is not asked yet: only when somebody wants to know more. By then most types in it are known.
struct Owed<'w> {
    what: What<'w>,
    tok: u32,
    callee: Option<CalleeId>,
}
#[derive(Clone, Copy)]
enum What<'w> {
    Goal(Ty),
    /// what this function demands of its arguments
    Func(&'w Func, Tys),
}

/// What must hold in one body.
#[derive(Default)]
pub struct SolveState {
    /// By question of `Open`: the token.
    pub toks: Vec<u32>,
    /// Questions whose impl a callee wants to know, and those that are answered already.
    pub callees: Vec<(u32, CalleeId)>,
    pub impls: Vec<(CalleeId, ImplId)>,
    /// What came up while a type was looked at, and is not asked yet.
    pub fresh: Vec<Ty>,
    /// Arguments that must be `Sized`. Looked at when the body ends.
    sized: Vec<Ty>,
    pub closures: Vec<ClosureSig>,
    pub errors: Vec<(Wrong, u32)>,
    drops: FxHashMap<Ty, Tri>,
    pub methods: u64,
    /// Room for a method lookup.
    pub steps: Vec<Step>,
    pub candidates: Vec<Candidate>,
}
impl SolveState {
    /// Emptied, for the next body.
    pub fn clear(&mut self) {
        let SolveState {
            toks,
            callees,
            impls,
            fresh,
            sized,
            closures,
            errors,
            drops,
            methods,
            steps: _,
            candidates: _,
        } = self;
        *methods = 0;
        toks.clear();
        callees.clear();
        impls.clear();
        fresh.clear();
        sized.clear();
        closures.clear();
        errors.clear();
        drops.clear();
    }
}

pub struct Solver<'w, W> {
    pub ty: Infer<'w>,
    pub door: Noted<'w, W>,
    pub lang: &'w Lang,
    /// What the body may rely on for its own parameters.
    pub env: EnvId,
    /// In an impl of a trait: that trait for its type.
    pub own_trait: Option<(TraitId, Ty)>,
    pub open: Open,
    owed: Vec<Owed<'w>>,
    pub s: SolveState,
}

impl<'w, W: Door> Solver<'w, W> {
    pub fn new(door: &'w W) -> Self {
        Solver {
            ty: Infer::new(door.solver(), door.sees()),
            door: Noted::new(door),
            lang: door.lang(),
            env: 0,
            own_trait: None,
            open: Open::default(),
            owed: Vec::new(),
            s: SolveState::default(),
        }
    }
    pub fn begin(&mut self, scope: ScopeId, env: EnvId, own_trait: Option<(TraitId, Ty)>) {
        self.ty.clear();
        self.open.clear();
        self.owed.clear();
        self.s.clear();
        self.door.begin(scope);
        (self.env, self.own_trait) = (env, own_trait);
    }

    // Questions to the tables, each noted.

    pub fn func(&mut self, id: FnId) -> &'w Func {
        self.door.func(id)
    }
    pub fn adt(&mut self, id: AdtId) -> &'w Adt {
        self.door.adt(id)
    }
    pub fn trait_(&mut self, id: TraitId) -> &'w Trait {
        self.door.trait_(id)
    }
    pub fn const_(&mut self, id: ConstId) -> &'w Const {
        self.door.const_(id)
    }
    /// The function of a trait of the language, by its number.
    pub fn trait_fn(&mut self, of: TraitId, n: usize) -> FnId {
        self.trait_(of).fns[n].1
    }
    pub fn trait_assoc(&mut self, of: TraitId, n: usize) -> AssocId {
        self.trait_(of).assocs[n].1
    }

    pub fn error(&mut self, wrong: Wrong, tok: u32) {
        if !self.s.errors.contains(&(wrong, tok)) {
            self.s.errors.push((wrong, tok))
        }
    }

    pub fn trial(&mut self) -> Trial {
        Trial { types: self.ty.start(), fresh: self.s.fresh.len() }
    }
    pub fn undo(&mut self, trial: Trial) {
        self.s.fresh.truncate(trial.fresh);
        self.ty.undo(trial.types);
    }
    pub fn keep(&mut self, trial: Trial) {
        self.ty.keep(trial.types)
    }
    pub fn is_older(&mut self, ty: Ty, than: &Trial) -> bool {
        self.ty.is_older(ty, &than.types)
    }

    // Types of declarations, with arguments for their parameters.

    /// Associated types are replaced by what they stand for; what cannot be said yet is a variable, and waits in
    /// `fresh`.
    pub fn inst(&mut self, ty: Ty, args: Tys) -> Ty {
        let ts = &self.ty.a.ts;
        if !ts.has(ty, flag::PARAM | flag::ALIAS) {
            return ty;
        }
        let ty = self.plain_inst(ty, args);
        self.normal(ty)
    }
    /// The same for each of these types.
    pub fn inst_all(&mut self, tys: &[Ty], args: Tys) -> Tys {
        let mut few = [Ty::NONE; 6];
        if tys.len() > few.len() {
            let all: Vec<Ty> = tys.iter().map(|ty| self.inst(*ty, args)).collect();
            return self.ty.make_list(&all);
        }
        for (new, ty) in few.iter_mut().zip(tys) {
            *new = self.inst(*ty, args)
        }
        self.ty.make_list(&few[..tys.len()])
    }
    /// Only puts the arguments in.
    pub fn plain_inst(&mut self, ty: Ty, args: Tys) -> Ty {
        if !self.ty.a.ts.has(ty, flag::PARAM) {
            return ty;
        }
        if let K::Param(n) = self.ty.a.ts.k(ty) {
            return self.ty.item(args, n);
        }
        let mut few = [Ty(0); 12];
        let list = self.ty.list(args);
        if list.len() <= few.len() {
            let len = list.len();
            few[..len].copy_from_slice(list);
            self.ty.a.inst(Sch { e: ty, x: ty }, &few[..len])
        } else {
            let list = list.to_vec();
            self.ty.a.inst(Sch { e: ty, x: ty }, &list)
        }
    }
    pub fn normal(&mut self, ty: Ty) -> Ty {
        if !self.ty.a.ts.has(ty, flag::ALIAS) {
            return ty;
        }
        let mut out = Vec::new();
        let ty = self.ty.a.norm(ty, &Asker::pend(ty, self.env), &mut out);
        self.s.fresh.extend(out.into_iter().map(|p| p.goal));
        ty
    }
    /// An opaque type that this body gives its hidden type is a variable, with what its declaration demands.
    pub fn open_opaques(&mut self, ty: Ty) -> Ty {
        if self.ty.a.own.is_empty() || !self.ty.a.ts.has(ty, flag::OPAQUE) {
            return ty;
        }
        let mut parts = Vec::new();
        self.ty.a.ts.visit(ty, &mut |t| {
            if let K::Opaque(d) = self.ty.a.ts.k(t)
                && self.ty.a.own.contains(&d)
                && !parts.contains(&t)
            {
                parts.push(t)
            }
            true
        });
        let vars: Vec<Ty> = parts.iter().map(|_| self.ty.var()).collect();
        let put = |this: &mut Self, ty: Ty| {
            this.ty
                .a
                .ts
                .map(ty, 0, &mut |_, t, _| parts.iter().position(|p| *p == t).map(|i| vars[i]))
        };
        for part in &parts {
            for (fact, _) in self.ty.a.item_facts(*part) {
                let goal = put(self, fact);
                self.s.fresh.push(goal);
            }
        }
        put(self, ty)
    }
    /// `<args[0] as Trait<..>>::Name`, or a variable for it that waits.
    pub fn norm(&mut self, assoc: AssocId, args: Tys) -> Ty {
        let ty = self.ty.make(TyKind::Assoc(assoc, args));
        self.normal(ty)
    }

    // Questions.

    pub fn goal(&mut self, of: TraitId, args: Tys) -> Ty {
        self.ty.with(K::Trait(D(of.0)), args)
    }
    /// Puts what a declaration demands of these arguments into `fresh`.
    pub fn need(&mut self, needs: &'w [Sch], args: Tys) {
        for need in needs {
            let goal = self.plain_inst(need.e, args);
            self.s.fresh.push(goal);
        }
    }
    pub fn register(&mut self, goal: Ty, tok: u32, callee: Option<CalleeId>) {
        self.owed.push(Owed { what: What::Goal(goal), tok, callee })
    }
    /// All that the use of a function demands. The callee wants to know the impl of the first that is about the
    /// function's own trait.
    pub fn need_fn(&mut self, func: &'w Func, args: Tys, tok: u32, callee: Option<CalleeId>) {
        if !func.needs.is_empty() || !func.sized.is_empty() {
            self.owed.push(Owed { what: What::Func(func, args), tok, callee })
        }
    }
    /// Asks what is owed, in the order in which it came up.
    fn ask_owed(&mut self) {
        let mut owed = std::mem::take(&mut self.owed);
        for Owed { what, tok, mut callee } in owed.drain(..) {
            let (func, args) = match what {
                What::Goal(goal) => {
                    let goal = self.ty.resolve(goal);
                    self.put(goal, tok, callee);
                    continue;
                }
                What::Func(func, args) => (func, args),
            };
            let args = self.ty.resolve_all(args);
            let own = match func.container {
                Container::Trait(of) => Some(K::Trait(D(of.0))),
                _ => None,
            };
            for need in &func.needs {
                let goal = self.plain_inst(need.e, args);
                let callee = if Some(self.ty.a.ts.k(goal)) == own {
                    callee.take()
                } else {
                    None
                };
                self.put(goal, tok, callee);
            }
            for &n in &func.sized {
                let ty = self.ty.item(args, n);
                if !self.ty.a.plainly_sized(ty, self.env) {
                    self.s.sized.push(ty)
                }
            }
        }
        self.owed = owed;
    }
    /// Answers a question at once, or enters it with those that wait.
    fn put(&mut self, goal: Ty, tok: u32, callee: Option<CalleeId>) {
        if callee.is_none()
            && let Some(answer) = self.ty.a.known_yes(goal, self.env)
        {
            return self.door.relies_on(answer);
        }
        let known = self.ty.a.known(goal, self.env, 0);
        // Most have no variables and hold. Nothing of them is needed later but the number of the answer.
        if let Some((V::Yes, by)) = known {
            self.note_answer(goal);
            if let (Some(callee), Some(Some(Cand::Impl(id)))) = (callee, by) {
                self.s.impls.push((callee, ImplId(id)))
            }
            return;
        }
        self.s.toks.push(tok);
        let q = self.open.add_as(goal, self.env, known);
        if let Some(callee) = callee {
            self.s.callees.push((q, callee))
        }
    }
    fn note_answer(&mut self, goal: Ty) {
        if self.door.is_off() || goal.is_local() {
            return;
        }
        let a = &self.ty.a;
        if let Some(answer) = a.table().find(a.ts.node(goal), goal, a.cut_env(goal, self.env)) {
            self.door.relies_on(answer)
        }
    }
    /// Asks what came up since.
    pub fn flush(&mut self, tok: u32) {
        for i in 0..self.s.fresh.len() {
            self.register(self.s.fresh[i], tok, None)
        }
        self.s.fresh.clear();
    }

    /// The questions that wait for this open variable.
    pub fn waiting(&mut self, var: Ty) -> Vec<Ty> {
        self.ask_owed();
        self.open.waiting(&mut self.ty.a, var)
    }

    /// Was something bound or asked for since the last `settle`? If not, no type can be known better than then.
    #[inline]
    pub fn has_news(&self) -> bool {
        !self.owed.is_empty() || self.open.has_news(&self.ty.a)
    }
    /// Looks at all that is new or was woken, until nothing more follows. rustc: `select_obligations_where_possible`.
    pub fn settle(&mut self) {
        debug_assert_eq!(self.ty.trials, 0);
        if !self.owed.is_empty() {
            self.ask_owed()
        }
        if self.open.has_news(&self.ty.a) {
            self.open.run(&mut self.ty.a)
        }
    }

    /// Does it hold? Leaves no trace.
    pub fn holds(&mut self, of: TraitId, args: Tys) -> Tri {
        let goal = self.goal(of, args);
        self.may(goal)
    }
    pub fn has(&mut self, ty: Ty, of: TraitId) -> Tri {
        let goal = self.ty.mk(K::Trait(D(of.0)), &[ty]);
        self.may(goal)
    }
    pub fn may(&mut self, goal: Ty) -> Tri {
        let goal = self.ty.resolve(goal);
        if self.ty.a.known_yes(goal, self.env).is_some() {
            return Tri::Yes;
        }
        if self.ty.a.on_variable(goal).is_some() {
            return Tri::Maybe;
        }
        let v = match self.ty.a.known(goal, self.env, 0) {
            Some((v, _)) => v,
            None => self.ty.a.probe(Asker::pend(goal, self.env)),
        };
        // What was tried and is not there: a new impl could change that.
        if v == V::No
            && let K::Trait(d) = self.ty.a.ts.k(goal)
        {
            self.door.relies_on_impls(TraitId(d.0))
        }
        Tri::of(v)
    }
    /// Can all that is in `fresh` from `first` on hold? Only within a trial, as what it says is bound.
    pub fn eval(&mut self, first: usize) -> Tri {
        // What has no variables is answered by itself. Only the others may tell each other something.
        let mut goals = Vec::new();
        let mut all = Tri::Yes;
        for i in first..self.s.fresh.len() {
            let goal = self.ty.resolve(self.s.fresh[i]);
            if self.ty.a.known_yes(goal, self.env).is_some() {
                continue;
            }
            match self.ty.a.known(goal, self.env, 0) {
                Some((V::Yes, _)) => {}
                Some((V::No, _)) => return Tri::No,
                Some((V::Maybe | V::Deep, _)) => all = Tri::Maybe,
                None => goals.push(Asker::pend(goal, self.env)),
            }
        }
        if goals.is_empty() {
            return all;
        }
        if let [only] = &goals[..]
            && self.ty.a.on_variable(only.goal).is_some()
        {
            return Tri::Maybe;
        }
        let before = std::mem::replace(&mut self.ty.a.whole, true);
        let v = self.ty.a.attempt(goals).0;
        self.ty.a.whole = before;
        match Tri::of(v) {
            Tri::Yes => all,
            is => is,
        }
    }

    /// The end: what was asked and does not hold, or was never decided. Answers are noted by their number.
    pub fn close(&mut self) {
        for q in 0..self.open.all.len() {
            let (v, root) = (self.open.all[q].v, self.open.all[q].root);
            match v {
                V::Yes => {}
                V::No => self.error(Wrong::TraitNotThere, self.s.toks[q]),
                V::Deep => self.error(Wrong::Endless, self.s.toks[q]),
                V::Maybe => {
                    if self.open.over.is_none() {
                        self.error(Wrong::ImplNotKnown, self.s.toks[q])
                    }
                }
            }
            if self.door.is_off() {
                continue;
            }
            let goal = self.ty.resolve(root);
            self.note_answer(goal);
        }
        let mut sized = std::mem::take(&mut self.s.sized);
        for ty in sized.drain(..) {
            let ty = self.ty.resolve(ty);
            if self.ty.a.ts.has(ty, flag::VAR | flag::ERR) || self.ty.a.plainly_sized(ty, self.env) {
                continue;
            }
            if self.has(ty, self.lang.sized) == Tri::No {
                self.error(Wrong::TraitNotThere, 0)
            }
        }
        self.s.sized = sized;
    }
    /// The impl by which a callee's own trait holds, if it is one.
    pub fn impls_of_callees(&mut self) -> Vec<(CalleeId, ImplId)> {
        let found = self
            .s
            .callees
            .iter()
            .filter_map(|&(q, callee)| match self.open.all[q as usize].by {
                Some(Some(Cand::Impl(id))) => Some((callee, ImplId(id))),
                _ => None,
            });
        self.s.impls.iter().copied().chain(found).collect()
    }

    // What is asked often of one type.

    pub fn is_copy(&mut self, ty: Ty) -> Tri {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            TyKind::Bool
            | TyKind::Char
            | TyKind::Never
            | TyKind::Int(_)
            | TyKind::Float(_)
            | TyKind::FnDef(..)
            | TyKind::FnPtr(_)
            | TyKind::Ptr { .. }
            | TyKind::Error => Tri::Yes,
            TyKind::Ref { mutable, .. } => {
                if mutable {
                    Tri::No
                } else {
                    Tri::Yes
                }
            }
            TyKind::Var(_) => {
                if self.ty.is_open(ty) {
                    Tri::Maybe
                } else {
                    Tri::Yes
                }
            }
            TyKind::Str | TyKind::Slice(_) | TyKind::Dyn(..) => Tri::No,
            TyKind::Tuple(tys) if tys.len == 0 => Tri::Yes,
            _ => {
                if let Some(known) = self.marked(ty, COPIES) {
                    return known;
                }
                let is = self.has(ty, self.lang.copy);
                self.mark(ty, COPIES, is)
            }
        }
    }
    /// What a type says of itself, whatever the bounds in scope: worked out once for the project, and noted in the
    /// type.
    #[inline]
    fn marked(&self, ty: Ty, what: u8) -> Option<Tri> {
        let node = self.ty.a.ts.node(ty);
        if ty.is_local() || node.flags & (flag::PARAM | flag::ALIAS | flag::OPAQUE) != 0 {
            return None;
        }
        match node.marks.load(Relaxed) >> what & 3 {
            1 => Some(Tri::Yes),
            2 => Some(Tri::No),
            _ => None,
        }
    }
    fn mark(&self, ty: Ty, what: u8, is: Tri) -> Tri {
        let node = self.ty.a.ts.node(ty);
        if !ty.is_local() && node.flags & (flag::PARAM | flag::ALIAS | flag::OPAQUE) == 0 {
            match is {
                Tri::Yes => {
                    node.marks.fetch_or(1 << what, Relaxed);
                }
                Tri::No => {
                    node.marks.fetch_or(2 << what, Relaxed);
                }
                Tri::Maybe => {}
            }
        }
        is
    }

    /// Is there something to do when a value of this type is dropped?
    pub fn drops(&mut self, ty: Ty) -> Tri {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            TyKind::Var(_) => {
                if self.ty.is_open(ty) {
                    Tri::Maybe
                } else {
                    Tri::No
                }
            }
            TyKind::Dyn(..) => Tri::Yes,
            TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Opaque(..) => {
                if self.is_copy(ty) == Tri::Yes {
                    Tri::No
                } else {
                    Tri::Yes
                }
            }
            TyKind::Tuple(tys) => self.any_drops((0..tys.len).map(|i| self.ty.item(tys, i)).collect()),
            TyKind::Array(of, _) | TyKind::Slice(of) => self.drops(of),
            TyKind::Closure(d, tys) => {
                let holds = self.ty.shallow(self.ty.item(tys, tys.len - 1));
                if self.ty.is_open(holds) {
                    return if self.closure(d).is_some_and(|c| !c.mentions) {
                        Tri::No
                    } else {
                        Tri::Maybe
                    };
                }
                self.drops(holds)
            }
            TyKind::Adt(adt, tys) => {
                let lang = self.lang;
                if adt == lang.box_ || adt == lang.vec || adt == lang.string {
                    return Tri::Yes;
                }
                if adt == lang.manually_drop || adt == lang.phantom {
                    return Tri::No;
                }
                if let Some(known) = self.marked(ty, DROPS) {
                    return known;
                }
                // One with parameters hangs on the bounds in scope: it is kept with the body.
                let fixed = !ty.is_local();
                if fixed && let Some(known) = self.s.drops.get(&ty) {
                    return *known;
                }
                let is = if self.has_drop(adt) {
                    Tri::Yes
                } else {
                    let item = self.adt(adt);
                    let first = self.s.fresh.len();
                    let mut parts = Vec::new();
                    if !item.is_union {
                        for field in item.variants.iter().flat_map(|v| &v.fields) {
                            parts.push(self.inst(field.ty, tys))
                        }
                    }
                    // What fields wait for is of no interest here: a variable drops, perhaps.
                    self.s.fresh.truncate(first);
                    self.any_drops(parts)
                };
                if fixed && self.ty.a.ts.has(ty, flag::PARAM | flag::ALIAS | flag::OPAQUE) {
                    self.s.drops.insert(ty, is);
                }
                self.mark(ty, DROPS, is)
            }
            _ => Tri::No,
        }
    }
    /// Of a field, where what it waits for is of no interest.
    pub fn inst_only(&mut self, ty: Ty, args: Tys) -> Ty {
        let first = self.s.fresh.len();
        let ty = self.inst(ty, args);
        self.s.fresh.truncate(first);
        ty
    }
    /// Can nothing in it be changed through a `&`? What is behind another reference does not count.
    pub fn is_frozen(&mut self, ty: Ty) -> bool {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            // A number whose type is not told yet is.
            TyKind::Var(_) => !self.ty.is_open(ty),
            TyKind::Dyn(..) | TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Opaque(..) => false,
            TyKind::Tuple(tys) => (0..tys.len).all(|i| self.is_frozen(self.ty.item(tys, i))),
            TyKind::Array(of, _) | TyKind::Slice(of) => self.is_frozen(of),
            TyKind::Closure(d, _) => self.closure(d).is_some_and(|c| !c.mentions),
            TyKind::Adt(adt, _) if adt == self.lang.phantom => true,
            TyKind::Adt(adt, _) if adt == self.lang.unsafe_cell => false,
            TyKind::Adt(adt, tys) => {
                let item = self.adt(adt);
                item.variants.iter().flat_map(|v| &v.fields).all(|field| {
                    let ty = self.inst_only(field.ty, tys);
                    self.is_frozen(ty)
                })
            }
            _ => true,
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
        self.door
            .solver()
            .index
            .by
            .contains_key(&(D(self.lang.drop.0), K::Adt(D(adt.0))))
    }
    pub fn closure(&self, d: D) -> Option<&ClosureSig> {
        self.s.closures.iter().find(|c| c.d == d)
    }
    pub fn closure_id(&self, ty: Ty) -> Option<ClosureId> {
        let K::Closure(d) = self.ty.a.ts.k(self.ty.shallow(ty)) else {
            return None;
        };
        self.s.closures.iter().position(|c| c.d == d).map(ClosureId::new)
    }
    /// The bounds in scope on this type: the trait and the whole goal, those from its own declaration included.
    pub fn bounds_on(&mut self, ty: Ty) -> Vec<(TraitId, Ty)> {
        let mut found = Vec::new();
        for clause in &self.ty.env(self.env).clauses {
            let ts = &self.ty.a.ts;
            let goal = match ts.k(clause.e) {
                K::For(_) => ts.kid(clause.e, 0),
                _ => clause.e,
            };
            let K::Trait(of) = ts.k(goal) else { continue };
            // Bounds of a set in scope have their associated types resolved already.
            if ts.kid(goal, 0) == ty {
                found.push((TraitId(of.0), goal))
            }
        }
        if matches!(self.ty.raw(ty), TyKind::Assoc(..) | TyKind::Opaque(..)) {
            for (fact, _) in self.ty.a.item_facts(ty) {
                let ts = &self.ty.a.ts;
                let goal = match ts.k(fact) {
                    K::For(_) => ts.kid(fact, 0),
                    _ => fact,
                };
                let K::Trait(of) = ts.k(goal) else { continue };
                if ts.kid(goal, 0) != ty {
                    continue;
                }
                // With all that stands above it.
                let supers = &self.trait_(TraitId(of.0)).supers;
                let args = self.ty.kids(goal);
                for (sup, pattern) in supers {
                    let goal = self.plain_inst(*pattern, args);
                    if !found.contains(&(*sup, goal)) {
                        found.push((*sup, goal))
                    }
                }
            }
        }
        found
    }
}
