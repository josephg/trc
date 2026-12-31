//! The door between a body and everything outside of it: the tables, each question to them noted once, and the solver.
//! What must hold waits in the solver's `Open`; here is only what the checker knows of it: the token, and which callee
//! wants to know the impl.

use crate::code::{AskLater, CalleeId, ClosureId, ClosureKind};
use crate::coerce::{Candidate, Step};
use crate::door::{BetweenThreads, Door, Noted, Question};
use crate::infer::{Infer, Told};
use crate::items::*;
use crate::problem::{Problem, Wrong};
use crate::token::Symbol;
use crate::types::{AssocId, ClosureItem, Ty, TyKind, Tys};
use derust_traits::env::Envs;
use derust_traits::items::{CoroutineKind, Scheme};
use derust_traits::known::{Source, Verdict};
use derust_traits::open::{Open, QuestionId, Related, Try};
use derust_traits::solve::{Choice, Declared, Outcome, Own, Pending};
use derust_traits::term::{Flags, Kind as TermKind, Mutability, Primitive};
use derust_traits::terms::{Noted as Mark, Terms};
use rustc_hash::FxHashMap;

/// What a type with one of these has depends on where it stands.
const HANGS_ON_BOUNDS: Flags = Flags::PARAM.or(Flags::ASSOC).or(Flags::OPAQUE);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tri {
    No,
    Maybe,
    Yes,
}
impl Tri {
    fn of(verdict: Verdict) -> Tri {
        match verdict {
            Verdict::Yes => Tri::Yes,
            Verdict::No => Tri::No,
            Verdict::Maybe | Verdict::TooDeep => Tri::Maybe,
        }
    }
}

#[derive(Clone, Copy)]
pub struct ClosureSig {
    pub item: ClosureItem,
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
    /// Of `const { .. }`: what its value has in it.
    pub has: Qualities,
    /// If it is an `async` one.
    pub of_async: Option<OfAsync>,
}
/// What an `async` closure is besides a closure that gives a coroutine. If that refers to what the closure holds, it
/// can't have the traits `Fn`, as the closure must stay where it is. For these, and for a call by value, there is a
/// second closure in its place, with a coroutine that takes along what the closure holds.
#[derive(Clone, Copy)]
pub struct OfAsync {
    /// Of the value.
    pub returns: Ty,
    /// The coroutine that it gives, once its text is read.
    pub gives: Option<ClosureId>,
    pub whole: Whole,
}
/// The second closure, and its coroutine.
#[derive(Clone, Copy)]
pub struct Whole {
    pub item: ClosureItem,
    /// A variable, as `ClosureSig::kind_var`.
    pub kind: Ty,
    pub gives: ClosureItem,
    pub gives_type: Ty,
    pub holds: Ty,
}

struct Trial {
    begun: Try,
    types: Told,
    not_general: usize,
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

/// How many types may lie within each other by value. rustc gives up at 128, if the crate does not say otherwise.
const DEEPEST: u32 = 256;

/// A question about a type that hangs on all that lies in it by value, as whether it needs a drop. Each type is asked
/// once, however often it is there.
///  A type that has itself in it has no size, which is an error where it is declared (E0072). It may also have larger
/// and larger ones in it: `struct A<T>(A<A<T>>)`. Then the question has no answer, and the body is not read.
pub struct Within<X> {
    /// `None`: it is being asked.
    known: FxHashMap<Ty, Option<X>>,
    depth: u32,
    pub endless: bool,
}
impl<X> Default for Within<X> {
    fn default() -> Self {
        Within { known: FxHashMap::default(), depth: 0, endless: false }
    }
}
impl<X: Copy> Within<X> {
    /// Asks `ty` by `ask`, unless its answer is known. `else_`: what is said if there is none.
    pub fn answer(&mut self, ty: Ty, else_: X, ask: impl FnOnce(&mut Self) -> X) -> X {
        match self.known.get(&ty) {
            Some(Some(known)) => return *known,
            Some(None) => self.endless = true,
            None => self.endless |= self.depth == DEEPEST,
        }
        if self.endless {
            return else_;
        }
        // The outermost is asked but once, or found one step further in.
        let is_inner = self.depth > 0;
        if is_inner {
            self.known.insert(ty, None);
        }
        self.depth += 1;
        let is = ask(self);
        self.depth -= 1;
        if is_inner {
            self.known.insert(ty, Some(is));
        }
        is
    }
}

/// What must hold in one body.
#[derive(Default)]
pub struct SolveState {
    /// By question of `Open`: the token.
    pub toks: Vec<u32>,
    /// Questions whose impl a callee wants to know, and those that are answered already.
    pub callees: Vec<(QuestionId, CalleeId)>,
    pub impls: Vec<(CalleeId, ImplId)>,
    /// What came up while a type was looked at, and is not asked yet.
    pub fresh: Vec<Ty>,
    /// Which of `hidden` are there because of an alias alone: this body need not tell what they are.
    pub aliases: std::ops::Range<usize>,
    /// Arguments that must be `Sized`. Looked at when the body ends.
    sized: Vec<Ty>,
    pub closures: Vec<ClosureSig>,
    pub errors: Vec<(Problem, u32)>,
    /// Tokens of values whose type fits but for a `for<..>` that is not general enough. Inference has gone on as if it
    /// did, as rustc's does, and leaves the refusal to the borrow checker.
    not_general: Vec<u32>,
    drops: FxHashMap<Ty, Tri>,
    /// The same for which are `Copy`.
    copies: FxHashMap<Ty, Tri>,
    /// It has to do with a type that has itself in it: see `Within`.
    pub endless: bool,
    pub methods: u64,
    /// See `Checked::unstable`.
    pub unstable: Vec<(Symbol, u32)>,
    /// See `Checked::lifetimes`.
    pub lifetimes: Vec<u32>,
    /// See `Checked::later`.
    pub later: Vec<AskLater>,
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
            aliases,
            sized,
            closures,
            errors,
            not_general,
            drops,
            copies,
            endless,
            methods,
            unstable,
            lifetimes,
            later,
            steps: _,
            candidates: _,
        } = self;
        *methods = 0;
        *endless = false;
        copies.clear();
        toks.clear();
        callees.clear();
        impls.clear();
        fresh.clear();
        *aliases = 0..0;
        sized.clear();
        closures.clear();
        errors.clear();
        not_general.clear();
        drops.clear();
        unstable.clear();
        lifetimes.clear();
        later.clear();
    }
}

pub struct Solver<'w, W> {
    pub ty: Infer<'w, W>,
    pub door: Noted<'w, W>,
    pub lang: &'w Lang,
    /// What the body may rely on for its own parameters.
    pub env: EnvId,
    /// In an impl of a trait: that trait for its type.
    pub own_trait: Option<(TraitId, Ty)>,
    /// The body that is read.
    pub body: Option<BodyId>,
    pub open: Open,
    /// How many trials are within each other now.
    trials: u32,
    owed: Vec<Owed<'w>>,
    pub s: SolveState,
}

impl<'w, W: Door> Solver<'w, W> {
    pub fn new(door: &'w W) -> Self {
        let mut solver = Solver {
            ty: Infer::new(door, door.sees()),
            door: Noted::new(door),
            lang: Door::lang(door),
            env: Envs::EMPTY,
            own_trait: None,
            body: None,
            open: Open::default(),
            trials: 0,
            owed: Vec::new(),
            s: SolveState::default(),
        };
        solver.note(true);
        solver
    }
    /// Whether each body says what it has asked: one switch for its own list and that of the solver.
    pub fn note(&mut self, on: bool) {
        self.door.turn(on);
        self.ty.a.note_reads(on);
    }
    pub fn begin(&mut self, scope: ScopeId, env: EnvId, own_trait: Option<(TraitId, Ty)>) {
        self.ty.clear();
        self.open.clear();
        self.trials = 0;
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
    /// May this enum get more variants, as far as the body has to care?
    pub fn is_open_adt(&mut self, id: AdtId) -> bool {
        let mark = self.adt(id).is_open;
        self.door.is_open(mark)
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

    pub fn error(&mut self, what: impl Into<Problem>, tok: u32) {
        let problem = (what.into(), tok);
        if !self.s.errors.contains(&problem) {
            self.s.errors.push(problem)
        }
    }

    // Trials. None may look at what waits, so `settle` comes before.

    /// Does this and then takes back all that it asked and found out of types.
    pub fn trying<X>(&mut self, f: impl FnOnce(&mut Self) -> X) -> X {
        let trial = self.begin_trial();
        let found = f(self);
        self.undo(trial);
        found
    }
    /// The same, but keeps it if something is found.
    pub fn trying_to<X>(&mut self, f: impl FnOnce(&mut Self) -> Option<X>) -> Option<X> {
        let trial = self.begin_trial();
        let found = f(self);
        if found.is_some() {
            self.trials -= 1;
            self.open.keep(trial.begun)
        } else {
            self.undo(trial)
        }
        found
    }
    fn begin_trial(&mut self) -> Trial {
        self.trials += 1;
        Trial {
            begun: self.open.begin(&self.ty.a),
            types: self.ty.told(),
            not_general: self.s.not_general.len(),
            fresh: self.s.fresh.len(),
        }
    }
    fn undo(&mut self, trial: Trial) {
        self.trials -= 1;
        self.s.fresh.truncate(trial.fresh);
        self.s.not_general.truncate(trial.not_general);
        self.open.undo(&mut self.ty.a, trial.begun);
        self.ty.forget_since(trial.types);
    }

    /// Makes the first a subtype of the second, as far as they are known; what is open waits. `false`: it can't be one,
    /// and nothing is bound.
    ///  Two types differ from their subtypes in lifetimes alone, so without a `for<..>` in them this makes them equal.
    /// But a type that is open may yet become one with a `for<..>`, so two open ones stay two.
    pub fn relate(&mut self, sub: Ty, sup: Ty) -> bool {
        let (sub, sup) = (self.ty.shallow(sub), self.ty.shallow(sup));
        if sub == sup {
            return true;
        }
        let related = self.open.relate(&mut self.ty.a, sub, sup, self.env);
        // What waits has a token like other questions.
        self.s.toks.resize(self.open.all().len(), self.ty.tok);
        match related {
            Related::Holds => true,
            // Of a function pointer itself it is a no, and another way may be tried.
            Related::NotGeneral if matches!(self.ty.raw(sub), TyKind::FnPtr(_)) => false,
            Related::NotGeneral => {
                self.s.not_general.push(self.ty.tok);
                true
            }
            Related::No => false,
        }
    }
    /// The type of a variable that gets a value of this type and has none of its own: the value's may become a subtype
    /// of it.
    pub fn supertype(&mut self, ty: Ty) -> Ty {
        if !self.ty.has_open(ty) {
            return ty;
        }
        let new = self.ty.var();
        self.relate(ty, new);
        new
    }

    // Types of declarations, with arguments for their parameters.

    /// Associated types are replaced by what they stand for; what cannot be said yet is a variable, and waits in
    /// `fresh`.
    pub fn inst(&mut self, ty: Ty, args: Tys) -> Ty {
        let ts = &self.ty.a.terms;
        if !ts.has(ty, Flags::PARAM.or(Flags::ASSOC)) {
            return ty;
        }
        let ty = self.plain_inst(ty, args);
        self.normal(ty)
    }
    /// The same for each of these types.
    pub fn inst_all(&mut self, tys: &[Ty], args: Tys) -> Tys {
        let mut few = [self.ty.plain.erased; 6];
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
        if !self.ty.a.terms.has(ty, Flags::PARAM) {
            return ty;
        }
        if let TermKind::Param(n) = self.ty.a.terms.kind(ty) {
            return self.ty.item(args, n);
        }
        let mut few = [ty; 12];
        let list = self.ty.list(args);
        if list.len() <= few.len() {
            let len = list.len();
            few[..len].copy_from_slice(list);
            self.ty.a.instantiate(Scheme { erased: ty, written: ty }, &few[..len])
        } else {
            let list = list.to_vec();
            self.ty.a.instantiate(Scheme { erased: ty, written: ty }, &list)
        }
    }
    pub fn normal(&mut self, ty: Ty) -> Ty {
        if !self.ty.a.terms.has(ty, Flags::ASSOC) {
            return ty;
        }
        let mut out = Vec::new();
        let ty = self.ty.a.normalize(ty, &Pending::new(ty, self.env), &mut out);
        self.s.fresh.extend(out.into_iter().map(|p| p.goal));
        ty
    }
    /// A module may have the name of a plain type, as `core::char` has. The name means the type if it stands alone, or
    /// if what is behind it is not in the module: `char::from`.
    pub fn plain_type(&mut self, module: ModuleId, name: Symbol, behind: Option<Symbol>) -> Option<Scheme> {
        let text = self.door.text(name);
        let plain = Primitive::ALL
            .into_iter()
            .find(|p| p.name() == text && *p != Primitive::Never)?;
        let mut has = |space, name| self.door.within(None, module, space, name).is_some();
        if behind.is_some_and(|name| has(Space::Types, name) || has(Space::Values, name)) {
            return None;
        }
        let ty = self.door.global().primitive(plain);
        Some(Scheme { erased: ty, written: ty })
    }
    /// The result of the body: an opaque type to which it gives the hidden type is a variable, with what its
    /// declaration demands.
    pub fn open_opaques(&mut self, ty: Ty) -> Ty {
        if self.ty.a.own.is_empty() {
            return ty;
        }
        let mut next = self.ty.a.hidden.len();
        let open = self.with_opened(ty, true);
        // What is demanded of one may name others: `impl Iterator<Item = impl Display>`.
        while let Some(&(opaque, _)) = self.ty.a.hidden.get(next) {
            next += 1;
            for Declared { fact, .. } in self.ty.a.declared_facts(opaque) {
                let goal = self.with_opened(fact, true);
                self.s.fresh.push(goal);
            }
        }
        open
    }
    /// The type with the variables of opaque types that this body defines. `new`: for those that have none, too.
    pub fn with_opened(&mut self, ty: Ty, new: bool) -> Ty {
        if !self.ty.a.terms.has(ty, Flags::OPAQUE) {
            return ty;
        }
        if new {
            let mut found = Vec::new();
            self.ty.a.terms.visit(ty, &mut |part| {
                let is_own = matches!(self.ty.a.terms.kind(part), TermKind::Opaque(id)
                    if self.ty.a.own.contains(&Own::Opaque(id)));
                if is_own && !found.contains(&part) && self.ty.a.hidden.iter().all(|(opaque, _)| *opaque != part) {
                    found.push(part)
                }
                true
            });
            for opaque in found {
                let var = self.ty.var();
                self.ty.a.hidden.push((opaque, var));
            }
        }
        let opened = &self.ty.a.hidden;
        self.ty
            .a
            .terms
            .map(ty, &mut |_, part, _| opened.iter().find(|(opaque, _)| *opaque == part).map(|(_, var)| *var))
    }
    /// The hidden types that the body has given, once all types are told, each beside its opaque one.
    pub fn hidden_types(&mut self) -> Result<Vec<(Ty, Ty)>, Wrong> {
        let mut found: Vec<(Ty, Ty)> = Vec::new();
        for (n, (opaque, var)) in self.ty.a.hidden.clone().into_iter().enumerate() {
            let ty = self.ty.closed(var);
            // What is only given by itself is never there. rustc has `()` for it.
            let is_untold = ty == opaque;
            if is_untold && self.s.aliases.contains(&n) {
                continue;
            }
            found.push((opaque, if is_untold { self.ty.plain.unit } else { ty }));
        }
        // One may name another that stands before or behind it.
        for _ in 0..found.len() {
            for n in 0..found.len() {
                let ty = self.ty.with_hidden(found[n].1, &found);
                found[n].1 = ty;
            }
        }
        let is_endless = found.iter().any(|(_, ty)| {
            let mut is = false;
            self.ty.a.terms.visit(*ty, &mut |part| {
                let own = |id| self.ty.a.own.contains(&Own::Opaque(id));
                is |= matches!(self.ty.a.terms.kind(part), TermKind::Opaque(id) if own(id));
                !is
            });
            is
        });
        if is_endless {
            Err(Wrong::OpaqueOfItself)
        } else {
            Ok(found)
        }
    }
    /// `<args[0] as Trait<..>>::Name`, or a variable for it that waits.
    pub fn norm(&mut self, assoc: AssocId, args: Tys) -> Ty {
        let ty = self.ty.make(TyKind::Assoc(assoc, args));
        self.normal(ty)
    }

    // Questions.

    pub fn goal(&mut self, of: TraitId, args: Tys) -> Ty {
        self.ty.with(TermKind::Trait(of), args)
    }
    /// Puts what a declaration demands of these arguments into `fresh`.
    pub fn need(&mut self, needs: &'w [Scheme], args: Tys) {
        for need in needs {
            let goal = self.plain_inst(need.erased, args);
            self.s.fresh.push(goal);
        }
    }
    pub fn register(&mut self, goal: Ty, tok: u32, callee: Option<CalleeId>) {
        self.owed.push(Owed { what: What::Goal(goal), tok, callee })
    }
    /// What an associated type demands of its own parameters, which somebody has written at `tok`.
    pub fn need_of_item(&mut self, assoc: AssocId, args: Tys, tok: u32) {
        for need in self.door.needs_of_assoc(assoc) {
            let goal = self.plain_inst(need.erased, args);
            self.register(goal, tok, None)
        }
    }
    /// A type that somebody has written: what it demands of its arguments must hold. rustc: `register_wf_obligation`.
    pub fn must_make_sense(&mut self, ty: Ty, tok: u32) {
        let has_parts = !self.ty.a.terms.children(self.ty.shallow(ty)).is_empty();
        if self.ty.a.terms.has(ty, Flags::OBJECT) && self.leaves_out_items(ty) {
            self.error(Wrong::UntoldInObject, tok)
        }
        if has_parts && !self.ty.has_error(ty) {
            let goal = self.ty.mk(TermKind::WellFormed, &[ty]);
            self.register(goal, tok, None)
        }
    }
    /// Is there an object in it that does not say what an associated type is?
    #[cold]
    fn leaves_out_items(&mut self, ty: Ty) -> bool {
        let (terms, door) = (&self.ty.a.terms, &self.door);
        let mut is_one = false;
        terms.visit(self.ty.shallow(ty), &mut |part| {
            if matches!(terms.kind(part), TermKind::Dyn) {
                let parts = || terms.children(part).iter().map(|part| terms.kind(*part));
                let is_told = |id: &AssocId| parts().any(|part| matches!(part, TermKind::DynAssoc(told, _) if told == *id));
                is_one |= parts().any(|part| match part {
                    TermKind::DynTrait(of, _) => !door.asked_of_object(of).iter().all(is_told),
                    _ => false,
                })
            }
            !is_one
        });
        is_one
    }
    /// All that the use of a function demands. The callee wants to know the impl of the first that is about the
    /// function's own trait.
    pub fn need_fn(&mut self, func: &'w Func, args: Tys, tok: u32, callee: Option<CalleeId>) {
        if !func.needs.is_empty() || !func.sized.is_empty() {
            self.owed.push(Owed { what: What::Func(func, args), tok, callee })
        }
    }
    /// Whether something asks that this open type has a size, as `Box::new(x)` does. rustc: `type_var_is_sized`.
    pub fn must_have_size(&self, open: Ty) -> bool {
        let open = self.ty.shallow(open);
        let is = |ty: Ty| self.ty.shallow(ty) == open;
        self.s.sized.iter().any(|ty| is(*ty))
            || self.owed.iter().any(|owed| match owed.what {
                What::Goal(_) => false,
                What::Func(func, args) => func.sized.iter().any(|n| is(self.ty.item(args, *n))),
            })
    }
    /// An open type stands where only one with a size can: a parameter of a closure.
    pub fn has_size(&mut self, open: Ty) {
        self.s.sized.push(open)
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
                Container::Trait(of) => Some(TermKind::Trait(of)),
                _ => None,
            };
            for need in &func.needs {
                let goal = self.plain_inst(need.erased, args);
                let callee = if Some(self.ty.a.terms.kind(goal)) == own {
                    callee.take()
                } else {
                    None
                };
                self.put(goal, tok, callee);
            }
            for &n in &func.sized {
                let ty = self.ty.item(args, n);
                if !self.ty.a.is_plainly_sized(ty, self.env) {
                    self.s.sized.push(ty)
                }
            }
        }
        self.owed = owed;
    }
    /// Answers a question at once, or enters it with those that wait.
    fn put(&mut self, goal: Ty, tok: u32, callee: Option<CalleeId>) {
        if callee.is_none() && self.ty.a.known_yes(goal, self.env).is_some() {
            return;
        }
        let goal = self.with_types_replaced(goal, tok);
        let known = self.ty.a.known(goal, self.env);
        // Most have no variables and hold. Nothing of them is needed later.
        if let Some(Outcome { verdict: Verdict::Yes, choice }) = known {
            if let (Some(callee), Choice::Is(Source::Impl(id))) = (callee, choice) {
                self.s.impls.push((callee, id))
            }
            return;
        }
        // A trial that was taken back may have left some.
        self.s.toks.truncate(self.open.all().len());
        self.s.toks.push(tok);
        let q = self.open.add_known(goal, self.env, known);
        if let Some(callee) = callee {
            self.s.callees.push((q, callee))
        }
    }
    /// A question with variables is tried several times, so its associated types are replaced before the first, as in
    /// rustc. What comes up with that is asked too. Not under a `for<..>`, which the solver has to enter for it.
    fn with_types_replaced(&mut self, goal: Ty, tok: u32) -> Ty {
        let is_plain = matches!(self.ty.a.terms.kind(goal), TermKind::Trait(_) | TermKind::Equal);
        if !is_plain || !goal.is_local() || !self.ty.a.terms.has(goal, Flags::ASSOC) {
            return goal;
        }
        let mut out = Vec::new();
        let goal = self.ty.a.normalize_goal(goal, &Pending::new(goal, self.env), &mut out);
        for more in out {
            self.put(more.goal, tok, None)
        }
        goal
    }
    /// Asks what came up since.
    #[inline]
    pub fn flush(&mut self, tok: u32) {
        if !self.s.fresh.is_empty() {
            self.register_fresh(tok)
        }
    }
    fn register_fresh(&mut self, tok: u32) {
        for i in 0..self.s.fresh.len() {
            self.register(self.s.fresh[i], tok, None)
        }
        self.s.fresh.clear();
    }

    /// The questions that wait for this open variable.
    pub fn waiting(&mut self, var: Ty) -> Vec<Ty> {
        self.ask_owed();
        self.open.waiting_for(&mut self.ty.a, var)
    }
    /// The same with what the impls demand by which alone they can hold.
    pub fn demands_on(&mut self, var: Ty) -> Vec<Ty> {
        self.ask_owed();
        self.open.demands_on(&mut self.ty.a, var)
    }

    /// Did a `!` come to this open type, or to one that is a subtype or supertype of it?
    pub fn comes_of_never(&mut self, ty: Ty) -> bool {
        // What waits for `ty` are also the questions of types so related to it.
        self.ty.is_marked_never(self.ty.shallow(ty))
            || self.waiting(ty).into_iter().any(|goal| {
                let terms = &self.ty.a.terms;
                terms.kind(goal) == TermKind::Subtype
                    && terms
                        .children(goal)
                        .iter()
                        .any(|side| self.ty.is_marked_never(self.ty.shallow(*side)))
            })
    }

    /// Was something bound or asked for since the last `settle`? If not, no type can be known better than then.
    #[inline]
    pub fn has_news(&self) -> bool {
        !self.owed.is_empty() || self.open.has_news(&self.ty.a)
    }
    /// Looks at all that is new or was woken, until nothing more follows. rustc: `select_obligations_where_possible`.
    pub fn settle(&mut self) {
        debug_assert_eq!(self.trials, 0);
        if !self.owed.is_empty() {
            self.ask_owed()
        }
        if self.open.has_news(&self.ty.a) {
            self.open.run(&mut self.ty.a)
        }
    }

    /// Is there an object in it of a trait that has none?
    #[cold]
    fn has_impossible_object(&mut self, goal: Ty) -> bool {
        let goal = self.ty.resolve(goal);
        let mut of = vec![];
        self.ty.a.terms.visit(goal, &mut |part| {
            if let TermKind::DynTrait(id, _) = self.ty.a.terms.kind(part) {
                of.push(id)
            }
            true
        });
        of.into_iter().any(|id| {
            let goal = self.ty.mk(TermKind::DynCompatible(id), &[]);
            self.may(goal) == Tri::No
        })
    }
    /// What is wrong if this goal does not hold.
    fn why_not(&mut self, goal: Ty) -> Wrong {
        let of = match self.ty.a.terms.kind(goal) {
            TermKind::Trait(of) => of,
            TermKind::DynCompatible(_) => return Wrong::NotDynCompatible,
            TermKind::ConstHasType => return Wrong::ConstantOfOtherType,
            TermKind::WellFormed if self.has_impossible_object(goal) => return Wrong::NotDynCompatible,
            _ => return Wrong::TraitNotThere,
        };
        let lang = self.lang;
        let once = [
            (lang.fn_, lang.fn_once),
            (lang.fn_mut, lang.fn_once),
            (lang.fn_once, lang.fn_once),
            (lang.async_fn, lang.async_fn_once),
            (lang.async_fn_mut, lang.async_fn_once),
        ];
        let goal = self.ty.resolve(goal);
        let Some((_, once)) = once.into_iter().find(|(fn_trait, _)| *fn_trait == of) else {
            let within = || self.ty.a.coroutine_within(self.ty.a.terms.child(goal, 0));
            return match self.door.between_threads(of).and_then(|asked| Some((asked, within()?))) {
                Some((BetweenThreads::Sent, CoroutineKind::Async)) => Wrong::FutureNotSent,
                Some((BetweenThreads::Shared, CoroutineKind::Async)) => Wrong::FutureNotShared,
                Some((BetweenThreads::Sent, _)) => Wrong::CoroutineNotSent,
                Some((BetweenThreads::Shared, _)) => Wrong::CoroutineNotShared,
                None => Wrong::TraitNotThere,
            };
        };
        let (me, input) = (self.ty.a.terms.child(goal, 0), self.ty.a.terms.child(goal, 1));
        let is_closure = self.closure_id(me).is_some();
        if is_closure && of != once {
            let args = self.ty.make_list(&[me, input]);
            if self.holds(once, args) != Tri::No {
                return Wrong::ClosureKind;
            }
        }
        // It can be called, though with something else.
        let own = match self.ty.kind(me) {
            TyKind::FnDef(id, _) if !self.func(id).is_unsafe => Some(self.func(id).params.len()),
            TyKind::FnPtr(all) => Some(all.len as usize - 1),
            _ => None,
        };
        let asked = match self.ty.kind(input) {
            TyKind::Tuple(all) => Some(all.len as usize),
            _ => None,
        };
        match (own, asked) {
            (Some(own), Some(asked)) if own != asked => Wrong::ClosureParamCount,
            (Some(_), Some(_)) => Wrong::ClosureParamTypes,
            _ => Wrong::TraitNotThere,
        }
    }
    pub fn are_same_but_for_lifetimes(&mut self, a: Ty, b: Ty) -> bool {
        let [a, b] = [a, b].map(|ty| {
            let ty = self.ty.resolve(ty);
            self.without_lifetimes(ty)
        });
        a == b
    }
    /// This type with every lifetime erased, also those that a `for` in it binds.
    fn without_lifetimes(&mut self, ty: Ty) -> Ty {
        let kind = match self.ty.a.terms.kind(ty) {
            kind if kind.is_lifetime() => return self.ty.plain.erased,
            TermKind::FnPointer(header, _) => TermKind::FnPointer(header, 0),
            TermKind::DynTrait(of, _) => TermKind::DynTrait(of, 0),
            TermKind::DynAssoc(of, _) => TermKind::DynAssoc(of, 0),
            kind => kind,
        };
        let parts = self.ty.a.terms.children(ty).to_vec();
        let parts: Vec<Ty> = parts.into_iter().map(|part| self.without_lifetimes(part)).collect();
        self.ty.mk(kind, &parts)
    }
    /// The goal `A: Trait` of `<A as Trait>::Item == B`, if that does not hold.
    fn trait_that_lacks(&mut self, goal: Ty) -> Option<Ty> {
        let goal = self.ty.resolve(goal);
        let item = matches!(self.ty.a.terms.kind(goal), TermKind::Equal).then(|| self.ty.a.terms.child(goal, 0))?;
        if !matches!(self.ty.a.terms.kind(item), TermKind::Assoc(_)) {
            return None;
        }
        let holds = self.ty.a.trait_goal_of(item);
        (self.may(holds) == Tri::No).then_some(holds)
    }
    /// Does it hold? Leaves no trace.
    pub fn holds(&mut self, of: TraitId, args: Tys) -> Tri {
        let goal = self.goal(of, args);
        self.may(goal)
    }
    pub fn has(&mut self, ty: Ty, of: TraitId) -> Tri {
        let goal = self.ty.mk(TermKind::Trait(of), &[ty]);
        self.may(goal)
    }
    /// Can this never be a type, whatever its open parts are?
    pub fn is_ill_formed(&mut self, ty: Ty) -> bool {
        let goal = self.ty.mk(TermKind::WellFormed, &[ty]);
        self.may(goal) == Tri::No
    }
    pub fn may(&mut self, goal: Ty) -> Tri {
        let goal = self.ty.resolve(goal);
        if self.ty.a.known_yes(goal, self.env).is_some() {
            return Tri::Yes;
        }
        if self.ty.a.waits_for(goal).is_some() {
            return Tri::Maybe;
        }
        Tri::of(match self.ty.a.known(goal, self.env) {
            Some(outcome) => outcome.verdict,
            None => self.ty.a.probe(Pending::new(goal, self.env)),
        })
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
            match self.ty.a.known(goal, self.env).map(|outcome| outcome.verdict) {
                Some(Verdict::Yes) => {}
                Some(Verdict::No) => return Tri::No,
                Some(Verdict::Maybe | Verdict::TooDeep) => all = Tri::Maybe,
                None => goals.push(Pending::new(goal, self.env)),
            }
        }
        if goals.is_empty() {
            return all;
        }
        if let [only] = &goals[..]
            && self.ty.a.waits_for(only.goal).is_some()
        {
            return Tri::Maybe;
        }
        match Tri::of(self.ty.a.try_all(goals).verdict) {
            Tri::Yes => all,
            is => is,
        }
    }

    /// What nothing told is a number of the usual size, or `!`. `f32::from(1.5)` has an `f32`, though `From` could
    /// mean others: rustc's `calculate_fallback_to_f32`.
    pub fn fall_back(&mut self) {
        if self.ty.falls_back_nowhere() {
            return;
        }
        let single = self.door.global().primitive(Primitive::F32);
        let from = TermKind::Trait(self.lang.from);
        let mut floats = Vec::new();
        for id in self.open.still_open() {
            // Without a number with a point in it, what an impl demands need not be looked for.
            if !self.ty.a.terms.has(self.open.get(id).goal, Flags::VAR) {
                continue;
            }
            for goal in self.open.demands_of(&mut self.ty.a, id) {
                if self.ty.a.terms.kind(goal) != from {
                    continue;
                }
                let (to, of) = (self.ty.a.terms.child(goal, 0), self.ty.a.terms.child(goal, 1));
                let of = self.ty.shallow(of);
                if self.ty.shallow(to) == single && matches!(self.ty.a.terms.kind(of), TermKind::FloatVar(_)) {
                    floats.push(of)
                }
            }
        }
        for float in floats {
            self.ty.unify(float, single);
        }
        self.ty.fall_back()
    }
    /// The end: what was asked and does not hold, or was never decided.
    pub fn close(&mut self) {
        let is_whole = self.open.too_deep().is_none();
        let questions: Vec<(Verdict, Ty, u32)> = self
            .open
            .all()
            .iter()
            .zip(&self.s.toks)
            .filter(|(question, _)| question.verdict != Verdict::Yes)
            .map(|(question, tok)| (question.verdict, question.goal, *tok))
            .collect();
        // The tokens at which a trait does not hold.
        let is_trait = |goal: Ty| matches!(self.ty.a.terms.kind(goal), TermKind::Trait(_));
        let lacking = questions.iter().filter(|(verdict, goal, _)| *verdict == Verdict::No && is_trait(*goal));
        let mut lacking: Vec<u32> = lacking.map(|(.., tok)| *tok).collect();
        for (verdict, goal, tok) in questions {
            let kind = self.ty.a.terms.kind(goal);
            let wrong = match verdict {
                Verdict::Yes => continue,
                // It has no such type because the trait does not hold, which is all that rustc says.
                Verdict::No if let Some(holds) = self.trait_that_lacks(goal) => {
                    if lacking.contains(&tok) {
                        continue;
                    }
                    lacking.push(tok);
                    self.why_not(holds)
                }
                Verdict::No if kind == TermKind::Subtype => Wrong::Mismatch,
                Verdict::No if kind == TermKind::Equal => Wrong::AssocMismatch,
                Verdict::No => self.why_not(goal),
                Verdict::TooDeep => Wrong::Endless,
                Verdict::Maybe if !is_whole => continue,
                Verdict::Maybe if kind == TermKind::Subtype => Wrong::TypeNotKnown,
                Verdict::Maybe => {
                    let goal = self.ty.closed(goal);
                    let is_told = !self.ty.a.terms.has(goal, Flags::VAR);
                    let hangs = self.ty.a.terms.has(goal, Flags::OPAQUE) || self.ty.a.is_about_own(goal);
                    if is_told && hangs {
                        self.s.later.push(AskLater { goal, env: self.env, at: tok });
                        continue;
                    }
                    match kind {
                        TermKind::Equal => Wrong::AssocNotKnown,
                        // That every parameter has.
                        TermKind::Trait(of) if of == self.lang.sized => Wrong::TypeNotKnown,
                        _ => Wrong::ImplNotKnown,
                    }
                }
            };
            self.error(wrong, tok)
        }
        let not_general: Vec<u32> = self.s.not_general.drain(..).collect();
        for tok in not_general {
            self.error(Wrong::Mismatch, tok)
        }
        let mut sized = std::mem::take(&mut self.s.sized);
        for ty in sized.drain(..) {
            let ty = self.ty.resolve(ty);
            if self.ty.a.terms.has(ty, Flags::VAR.or(Flags::ERROR)) || self.ty.a.is_plainly_sized(ty, self.env) {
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
        let found = self.s.callees.iter().filter_map(|&(q, callee)| match self.open.get(q).choice {
            Choice::Is(Source::Impl(id)) => Some((callee, id)),
            _ => None,
        });
        self.s.impls.iter().copied().chain(found).collect()
    }

    // What is asked often of one type.

    pub fn is_copy(&mut self, ty: Ty) -> Tri {
        let ty = self.ty.shallow(ty);
        match self.ty.a.terms.kind(ty) {
            TermKind::Primitive(Primitive::Str) | TermKind::Slice | TermKind::Dyn => Tri::No,
            TermKind::Primitive(_)
            | TermKind::Function(_)
            | TermKind::FnPointer(..)
            | TermKind::Pointer(_)
            | TermKind::Ref(Mutability::Not)
            | TermKind::Error => Tri::Yes,
            TermKind::Ref(Mutability::Mut) => Tri::No,
            TermKind::TypeVar(_) => Tri::Maybe,
            // Of a number that is not told yet, whichever it is; a constant's is never asked.
            kind if kind.variable().is_some() => Tri::Yes,
            TermKind::Tuple if ty == self.ty.plain.unit => Tri::Yes,
            _ => {
                if let Some(known) = self.marked(ty, Mark::Copy) {
                    return known;
                }
                // One that hangs on the bounds in scope is kept with the body, but not one that the body itself
                // defines.
                let is_kept = !ty.is_local() && !self.ty.a.terms.has(ty, Flags::OPAQUE);
                if is_kept && let Some(known) = self.s.copies.get(&ty) {
                    return *known;
                }
                let is = self.has(ty, self.lang.copy);
                if is_kept && !self.may_be_marked(ty) {
                    self.s.copies.insert(ty, is);
                }
                self.mark(ty, Mark::Copy, is)
            }
        }
    }
    /// What a type says of itself, whatever the bounds in scope: worked out once for the project, and noted in the
    /// type.
    #[inline]
    fn marked(&mut self, ty: Ty, what: Mark) -> Option<Tri> {
        if !self.may_be_marked(ty) {
            return None;
        }
        let is = self.ty.a.terms.noted(ty, what)?;
        self.door.relies_on_type(match what {
            Mark::Copy => Question::IsCopy(ty),
            _ => Question::Drops(ty),
        });
        Some(if is { Tri::Yes } else { Tri::No })
    }
    fn mark(&self, ty: Ty, what: Mark, is: Tri) -> Tri {
        if is != Tri::Maybe && self.may_be_marked(ty) {
            self.ty.a.terms.note(ty, what, is == Tri::Yes)
        }
        is
    }
    fn may_be_marked(&self, ty: Ty) -> bool {
        !ty.is_local() && !self.ty.a.terms.has(ty, HANGS_ON_BOUNDS)
    }

    /// Is there something to do when a value of this type is dropped?
    pub fn drops(&mut self, ty: Ty) -> Tri {
        let mut within = Within::default();
        let is = self.drops_within(ty, &mut within);
        self.s.endless |= within.endless;
        is
    }
    fn drops_within(&mut self, ty: Ty, within: &mut Within<Tri>) -> Tri {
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
            TyKind::Tuple(tys) if tys.len == 0 => Tri::No,
            TyKind::Tuple(tys) => within.answer(ty, Tri::No, |within| {
                self.any_drops((0..tys.len).map(|i| self.ty.item(tys, i)).collect(), within)
            }),
            TyKind::Array(of, _) | TyKind::Slice(of) => self.drops_within(of, within),
            // What it keeps while it rests is told later.
            TyKind::Coroutine(..) => Tri::Yes,
            TyKind::Closure(d, _) => {
                let holds = self.ty.shallow(self.closure_holds(ty));
                if self.ty.is_open(holds) {
                    return if self.closure(d).is_some_and(|c| !c.mentions) {
                        Tri::No
                    } else {
                        Tri::Maybe
                    };
                }
                self.drops_within(holds, within)
            }
            TyKind::Adt(adt, tys) => {
                let lang = self.lang;
                if [lang.box_, lang.vec, lang.string].contains(&Some(adt)) {
                    return Tri::Yes;
                }
                if adt == lang.manually_drop || adt == lang.phantom {
                    return Tri::No;
                }
                if let Some(known) = self.marked(ty, Mark::NeedsDrop) {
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
                            parts.push(self.inst(field.ty.erased, tys))
                        }
                    }
                    // What fields wait for is of no interest here: a variable drops, perhaps.
                    self.s.fresh.truncate(first);
                    within.answer(ty, Tri::No, |within| self.any_drops(parts, within))
                };
                if within.endless {
                    return is;
                }
                if fixed && self.ty.a.terms.has(ty, HANGS_ON_BOUNDS) {
                    self.s.drops.insert(ty, is);
                }
                self.mark(ty, Mark::NeedsDrop, is)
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
        let mut within = Within::default();
        let is = self.frozen_within(ty, &mut within);
        self.s.endless |= within.endless;
        is
    }
    fn frozen_within(&mut self, ty: Ty, within: &mut Within<bool>) -> bool {
        let ty = self.ty.shallow(ty);
        match self.ty.raw(ty) {
            // A number whose type is not told yet is.
            TyKind::Var(_) => !self.ty.is_open(ty),
            TyKind::Dyn(..) | TyKind::Param(_) | TyKind::Assoc(..) | TyKind::Opaque(..) => false,
            TyKind::Tuple(tys) => within
                .answer(ty, false, |within| (0..tys.len).all(|i| self.frozen_within(self.ty.item(tys, i), within))),
            TyKind::Array(of, _) | TyKind::Slice(of) => self.frozen_within(of, within),
            TyKind::Closure(d, _) => self.closure(d).is_some_and(|c| !c.mentions),
            TyKind::Coroutine(..) => false,
            TyKind::Adt(adt, _) if adt == self.lang.phantom => true,
            TyKind::Adt(adt, _) if adt == self.lang.unsafe_cell => false,
            TyKind::Adt(adt, tys) => {
                let item = self.adt(adt);
                within.answer(ty, false, |within| {
                    item.variants.iter().flat_map(|v| &v.fields).all(|field| {
                        let ty = self.inst_only(field.ty.erased, tys);
                        self.frozen_within(ty, within)
                    })
                })
            }
            _ => true,
        }
    }
    fn any_drops(&mut self, tys: Vec<Ty>, within: &mut Within<Tri>) -> Tri {
        let mut is = Tri::No;
        for ty in tys {
            match self.drops_within(ty, within) {
                Tri::Yes => return Tri::Yes,
                Tri::Maybe => is = Tri::Maybe,
                Tri::No => {}
            }
        }
        is
    }
    /// The plain type of this name.
    pub fn primitive_named(&self, name: crate::token::Symbol) -> Option<Ty> {
        let text = self.door.text(name);
        let found = derust_traits::term::Primitive::ALL.into_iter().find(|p| p.name() == text)?;
        Some(self.door.global().primitive(found))
    }
    /// It has an `impl Drop` itself.
    pub fn has_drop(&mut self, adt: AdtId) -> bool {
        self.door.has_impls(self.lang.drop, adt)
    }
    pub fn closure(&self, item: ClosureItem) -> Option<&ClosureSig> {
        self.s.closures.iter().find(|c| c.item == item)
    }
    /// The tuple of what a closure of this type holds.
    fn closure_holds(&self, ty: Ty) -> Ty {
        let behind = usize::from(matches!(self.ty.a.terms.kind(ty), TermKind::AsyncClosure(_)));
        let parts = self.ty.a.terms.children(ty);
        parts[parts.len() - 1 - behind]
    }
    pub fn closure_id(&self, ty: Ty) -> Option<ClosureId> {
        let item = match self.ty.a.terms.kind(self.ty.shallow(ty)) {
            TermKind::Closure(item) => item,
            TermKind::AsyncClosure(item) => ClosureItem(item.0),
            _ => return None,
        };
        self.s.closures.iter().position(|c| c.item == item).map(ClosureId::new)
    }
    /// The bounds in scope on this type: the trait and the whole goal, those from its own declaration included. For the
    /// lifetimes of a `for<..>` around a bound any will do, as for all that are erased.
    pub fn bounds_on(&mut self, ty: Ty) -> Vec<(TraitId, Ty)> {
        let mut found = Vec::new();
        // What is known of its arguments is put in, as the declared bounds have it.
        let ty = self.ty.resolve(ty);
        let any = self.ty.plain.erased;
        let within = |ts: &mut Terms, bound: Ty| match ts.kind(bound) {
            TermKind::ForAll(count) => ts.open(ts.inside_for(bound), &vec![any; count as usize]),
            _ => bound,
        };
        for clause in self.door.bounds(self.env).clauses() {
            let ts = &mut self.ty.a.terms;
            let goal = within(ts, clause.erased);
            let TermKind::Trait(of) = ts.kind(goal) else { continue };
            // Bounds of a set in scope have their associated types resolved already.
            if ts.child(goal, 0) == ty {
                found.push((of, goal))
            }
        }
        if matches!(self.ty.raw(ty), TyKind::Assoc(..) | TyKind::Opaque(..)) {
            for Declared { fact, .. } in self.ty.a.declared_facts(ty) {
                let ts = &mut self.ty.a.terms;
                let goal = within(ts, fact);
                let TermKind::Trait(of) = ts.kind(goal) else { continue };
                if ts.child(goal, 0) != ty {
                    continue;
                }
                // With all that stands above it.
                let supers = &self.trait_(of).supers;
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
