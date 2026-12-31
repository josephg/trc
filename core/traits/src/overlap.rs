//! May two impls fit the same types? Asked as rustc asks it: with the rules of the new solver, for all of time, so that
//! an impl which another crate may still add counts as one that is there.
use crate::{env::Envs, ids::*, items::*, known::*, lifetimes::Side, reads::Read, solve::*, term::*, trial::Trial};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Overlap {
    /// No type fits both.
    Apart,
    May,
    /// Not shown apart within the depth allowed, which counts as `May`.
    TooDeep,
}
derust_holding::holds_nothing!(Overlap);

/// Who asks whether impls overlap.
#[derive(Clone, Copy)]
pub struct Observer<'w> {
    pub here: CrateId,
    /// What it sees; `None`: all.
    pub sees: Option<&'w Crates>,
    /// Whether it has `feature(with_negative_coherence)`, as core and alloc do: then an impl that says no is a proof.
    pub negative_counts: bool,
}

const LIMIT: u16 = 128;
const FUEL: u64 = 100_000;
/// How many pairs of parts `are_unlike` looks at.
const PATIENCE: u32 = 500;

pub fn overlap<I: Items>(items: &I, from: Observer, a: ImplId, b: ImplId, trace: Option<fn(&str)>) -> Overlap {
    overlap_in(items, from, a, b, trace, None)
}
/// The same, and all that the answer rests on. None of it is kept in the tables of answers, as it counts impls that
/// nobody has written yet.
pub fn overlap_with_reads<I: Items>(
    items: &I,
    from: Observer,
    a: ImplId,
    b: ImplId,
    trial: Trial,
) -> (Overlap, Box<[Read]>) {
    let mut reads = vec![];
    let overlap = overlap_in(items, from, a, b, None, Some((&mut reads, trial)));
    reads.sort_unstable();
    reads.dedup();
    (overlap, reads.into())
}
/// An impl without a trait: its parameters, its type and what it demands.
pub struct Inherent {
    pub params: Box<[ParamKind]>,
    pub me: Scheme,
    pub clauses: Vec<Scheme>,
}
/// The same for two of these. rustc: `overlapping_inherent_impls`.
pub fn inherent_overlap<I: Items>(items: &I, from: Observer, a: &Inherent, b: &Inherent) -> Overlap {
    if are_unlike(items.terms(), a.me.erased, b.me.erased, &mut PATIENCE.clone()) {
        return Overlap::Apart;
    }
    let mut asker = Asker::new(items, Rules::New, Mode::Overlap);
    asker.set_here(from.here);
    asker.sees = from.sees;
    asker.settings = Settings { limit: LIMIT, fuel: FUEL, strict_view: true, ..Settings::default() };
    let [a, b] = [a, b].map(|own| Headed { params: &own.params, head: own.me, clauses: &own.clauses });
    asker.may_overlap(a, b, None)
}
/// Do the heads of two impls differ already in what their types are made of, whatever their parameters stand for? Most
/// pairs do, and then nothing has to be instantiated.
fn are_unlike(terms: &Global, a: Term, b: Term, patience: &mut u32) -> bool {
    /// What stands for something else, or takes the solver to compare.
    fn is_open(kind: Kind) -> bool {
        use Kind::*;
        matches!(kind, Param(_) | Assoc(_) | Opaque(_) | Alias(_) | Unevaluated(_) | Error | Pattern | UnsafeBinder(_))
            || kind.variable().is_some()
            || matches!(kind, Slot(..))
    }
    // A type may have the same part twice at each level.
    if *patience == 0 {
        return false;
    }
    *patience -= 1;
    let kinds = (terms.kind(a), terms.kind(b));
    if a == b || is_open(kinds.0) || is_open(kinds.1) || kinds.0.is_lifetime() || kinds.1.is_lifetime() {
        return false;
    }
    let are_same = match kinds {
        // How many lifetimes it binds may show only when an associated type in it is replaced.
        (Kind::FnPointer(a, _), Kind::FnPointer(b, _)) => a == b,
        (Kind::DynTrait(a, _), Kind::DynTrait(b, _)) => a == b,
        (Kind::DynAssoc(a, _), Kind::DynAssoc(b, _)) => a == b,
        // One that says no and one that says yes are about the same trait.
        (Kind::Trait(_) | Kind::NotTrait(_), Kind::Trait(_) | Kind::NotTrait(_)) => true,
        (a, b) => a == b,
    };
    let (a, b) = (terms.children(a), terms.children(b));
    !are_same || a.len() != b.len() || a.iter().zip(b).any(|(a, b)| are_unlike(terms, *a, *b, patience))
}
fn overlap_in<I: Items>(
    items: &I,
    from: Observer,
    a: ImplId,
    b: ImplId,
    trace: Option<fn(&str)>,
    mut reads: Option<(&mut Vec<Read>, Trial)>,
) -> Overlap {
    // Who notes what was read wants that for this answer, too.
    if reads.is_none() && are_unlike(items.terms(), items.impl_(a).head.erased, items.impl_(b).head.erased, &mut PATIENCE.clone()) {
        return Overlap::Apart;
    }
    let trial = reads.as_ref().map(|(_, trial)| *trial);
    let asker = |mode| {
        let mut asker = Asker::new(items, Rules::New, mode);
        asker.set_here(from.here);
        asker.sees = from.sees;
        asker.settings = Settings { limit: LIMIT, fuel: FUEL, strict_view: true, trace, ..Settings::default() };
        if let Some(trial) = trial {
            asker.note_reads(true);
            asker.plant(trial);
        }
        asker
    };
    let mut keep = |asker: &mut Asker<I>| {
        if let Some((reads, _)) = &mut reads {
            reads.extend(asker.take_reads());
        }
    };
    if from.negative_counts {
        for (a, b) in [(a, b), (b, a)] {
            let mut asker = asker(Mode::Overlap);
            let is_apart = asker.promise_apart(a, b);
            keep(&mut asker);
            if is_apart {
                return Overlap::Apart;
            }
        }
    }
    let mut asker = asker(Mode::Overlap);
    let overlap = asker.may_overlap(items.impl_(a).into(), items.impl_(b).into(), trace);
    keep(&mut asker);
    overlap
}

/// What decides what an impl is for.
#[derive(Clone, Copy)]
struct Headed<'a> {
    params: &'a [ParamKind],
    /// The goal that it proves, or its type if it has no trait.
    head: Scheme,
    clauses: &'a [Scheme],
}
impl<'a> From<&'a Impl> for Headed<'a> {
    fn from(of: &'a Impl) -> Self {
        Headed { params: &of.params, head: of.head, clauses: &of.clauses }
    }
}
/// Two impls whose headers were made equal.
struct Meeting {
    /// What must then hold.
    goals: Vec<Pending>,
    /// The arguments of both.
    arguments: [Vec<Term>; 2],
}

/// Whether a clause is about lifetimes only, which do not tell impls apart.
fn is_outlives(kind: Kind) -> bool {
    matches!(kind, Kind::Outlives | Kind::TypeOutlives)
}

impl<I: Items> Asker<'_, I> {
    fn may_overlap(&mut self, a: Headed, b: Headed, trace: Option<fn(&str)>) -> Overlap {
        let Some(Meeting { goals, .. }) = self.meet(a, b) else {
            return Overlap::Apart;
        };
        // Each alone and not deep: a no near the surface must be found before a goal that never ends has used up the
        // search.
        const NEAR: u16 = 8;
        self.settings = Settings { limit: NEAR, trace: None, ..self.settings };
        if goals.iter().any(|goal| self.probe(goal.clone()) == Verdict::No) {
            return Overlap::Apart;
        }
        self.settings = Settings { limit: LIMIT, trace, ..self.settings };
        self.forget_forms();
        match self.try_all(goals).verdict {
            Verdict::No => Overlap::Apart,
            Verdict::TooDeep => Overlap::TooDeep,
            Verdict::Yes | Verdict::Maybe => Overlap::May,
        }
    }
    /// `None`: the headers cannot be equal.
    fn meet(&mut self, a: Headed, b: Headed) -> Option<Meeting> {
        let mut goals = vec![];
        let mut enter = |an_impl: Headed| {
            let arguments = self.fresh(an_impl.params);
            let head = self.instantiate(an_impl.head, &arguments);
            let head = self.normalize(head, &Pending::new(head, Envs::EMPTY), &mut goals);
            for &clause in an_impl.clauses {
                if !is_outlives(self.terms.kind(clause.erased)) {
                    let goal = self.instantiate(clause, &arguments);
                    goals.push(Pending::new(goal, Envs::EMPTY));
                }
            }
            (head, arguments)
        };
        let ((head_a, of_a), (head_b, of_b)) = (enter(a), enter(b));
        // Of an impl that says no and one that says yes only the arguments are the same.
        let is_met = match self.terms.kind(head_a) {
            Kind::Trait(_) | Kind::NotTrait(_) => self.unify_children(head_a, head_b),
            _ => self.unify(head_a, head_b),
        };
        is_met.then_some(Meeting { goals, arguments: [of_a, of_b] })
    }

    /// Whether something that the second impl needs is known not to hold because of an impl that says so, given all
    /// that the first one needs.
    fn promise_apart(&mut self, a: ImplId, b: ImplId) -> bool {
        /// Behind the parameters of all impls.
        const FIRST_UNKNOWN: u32 = 1000;
        let Some(Meeting { arguments: [of_a, of_b], .. }) = self.meet(self.items.impl_(a).into(), self.items.impl_(b).into()) else {
            return false;
        };
        // What is still open becomes some type that nothing is known of.
        let mut open = vec![];
        for &argument in of_a.iter().chain(&of_b) {
            let argument = self.resolve(argument);
            self.unbound(argument, &mut open);
        }
        for (i, variable) in (FIRST_UNKNOWN..).zip(open) {
            let unknown = self.terms.make(Kind::Param(i), &[]);
            self.plug(variable, unknown);
        }
        let given = self.all_that_it_needs(a, &of_a).into_iter().filter(|goal| !goal.is_local());
        let given = given.map(|goal| Scheme { erased: goal, written: goal }).collect();
        let env = self.items.envs().add(self.items.terms(), given);
        let needs = self.all_that_it_needs(b, &of_b);
        self.set_mode(Mode::Check);

        // The first impl may promise that a type holds no lifetime but 'static.
        let mut lasting = vec![];
        for clause in &self.items.impl_(a).clauses {
            let written = clause.written;
            if self.terms.kind(written) == Kind::TypeOutlives
                && self.terms.kind(self.terms.child(written, 1)) == Kind::Static
            {
                let of = Scheme {
                    erased: self.terms.child(clause.erased, 0),
                    written: self.terms.child(written, 0),
                };
                let of = self.instantiate(of, &of_a);
                lasting.push(self.resolve(of));
            }
        }
        needs.into_iter().any(|goal| {
            let Kind::Trait(id) = self.terms.kind(goal) else {
                return false;
            };
            let arguments = self.terms.children(goal).to_vec();
            let not = self.terms.make(Kind::NotTrait(id), &arguments);
            let Some(question) = Question::new(&self.terms, not) else {
                return false;
            };
            // One that asks more of lifetimes says nothing of a type that is not known.
            self.probe(Pending::new(not, env)) == Verdict::Yes
                && self
                    .rules_of(question, env)
                    .iter()
                    .all(|rule| matches!(rule.0, Side::Type(t) if lasting.contains(&t)))
        })
    }
    /// The conditions of an impl, with all supertraits.
    fn all_that_it_needs(&mut self, id: ImplId, arguments: &[Term]) -> Vec<Term> {
        let mut all = vec![];
        for &clause in &self.items.impl_(id).clauses {
            let goal = self.instantiate(clause, arguments);
            let goal = self.resolve(goal);
            match self.terms.kind(self.terms.inside_for(goal)) {
                Kind::Trait(_) => {
                    for above in self.supertraits(goal) {
                        if !all.contains(&above) {
                            all.push(above);
                        }
                    }
                }
                Kind::Equal => all.push(goal),
                _ => {}
            }
        }
        all
    }

    // ---- who may add an impl

    /// Whether all impls that could ever be written for this are known here. `false`: a crate that uses this one may
    /// add one, or a crate that this one uses.
    pub(crate) fn is_knowable(&self, goal: Term) -> bool {
        let (Some(here), Kind::Trait(id)) = (self.here(), self.terms.kind(goal)) else {
            return true;
        };
        let arguments = self.terms.children(goal);
        if arguments.iter().any(|&t| self.first_own(t, Owner::LaterCrate).is_some()) {
            return false;
        }
        if self.items.crate_of(Item::Trait(id)) == here || self.items.trait_(id).is_some_and(|t| t.is_fundamental || t.is_implicit) {
            return true;
        }
        arguments.iter().find_map(|&t| self.first_own(t, Owner::Crate(here))) == Some(First::Own)
    }
    /// The orphan rule on one argument: what decides whether it belongs to the crate. `None`: nothing in it.
    fn first_own(&self, term: Term, whose: Owner) -> Option<First> {
        let term = self.shallow(term);
        let own = |item| (whose == Owner::Crate(self.items.crate_of(item))).then_some(First::Own);
        // It may become anything: also a type of a crate that is written later.
        let unknown = || match whose {
            Owner::LaterCrate => Some(First::Own),
            Owner::Crate(_) => Some(First::Unknown),
        };
        match self.terms.kind(term) {
            Kind::TypeVar(_) | Kind::IntVar(_) | Kind::FloatVar(_) | Kind::Param(_) => unknown(),
            Kind::Assoc(_) | Kind::Opaque(_) | Kind::Alias(_) if self.terms.has(term, Flags::VAR) => unknown(),
            Kind::Ref(_) => self.first_own(self.terms.child(term, 1), whose),
            Kind::Adt(id) => own(Item::Adt(id)).or_else(|| {
                let adt = self.items.adt(id).filter(|adt| adt.is_fundamental)?;
                let first_type = adt.params.iter().position(|&p| p == ParamKind::Type)?;
                self.first_own(self.terms.child(term, first_type), whose)
            }),
            Kind::Foreign(id) => own(Item::Foreign(id)),
            Kind::Closure(id) => own(Item::Closure(id)),
            Kind::AsyncClosure(id) => own(Item::AsyncClosure(id)),
            Kind::Coroutine(id) | Kind::Witness(id) => own(Item::Coroutine(id)),
            Kind::Dyn => crate::heads::main_trait(&self.terms, term).and_then(|(id, _)| own(Item::Trait(id))),
            _ => None,
        }
    }
}

/// For which crate the orphan rule is asked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Owner {
    Crate(CrateId),
    /// Some crate that is still to be written.
    LaterCrate,
}

/// What an argument comes to first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum First {
    /// A type of that crate.
    Own,
    /// A type that is not known yet.
    Unknown,
}
