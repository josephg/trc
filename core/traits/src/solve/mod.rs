//! One question: which impl, bound or built-in rule answers it, and what is left to ask.
//!  `select` finds the candidate, `confirm` applies it and names the nested goals, `attempt` goes on with these as far
//! as it can. A goal without inference variables goes through `ask`, one answer for the project. The rules in which
//! rustc's two solvers differ are the places that look at `Asker::rules`.
mod answers;
mod assoc;
mod builtin;
mod confirm;
mod fit;
mod formed;
mod forms;
mod marks;
mod placeholders;
mod replay;
mod select;
mod steps;
mod subtype;
mod unify;
mod unsize;
mod variables;

use crate::{
    ids::*,
    items::*,
    known::*,
    reads::{Read, Rows},
    term::*,
    terms::Terms,
    trial::Trial,
};
use rustc_hash::{FxHashMap, FxHashSet};
use std::rc::Rc;

pub(crate) use answers::implied_by;
pub use answers::Question;
pub use fit::Fit;
pub use placeholders::{Relation, RelationKind};
pub use select::Declared;
pub(crate) use subtype::Compared;
pub(crate) use variables::Mark;
use {answers::Search, forms::Forms, placeholders::ForLifetimes, variables::Variables};

/// What a goal about a trait was found to hold by, so far.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Choice {
    #[default]
    Undecided,
    /// Nothing can prove it.
    Nothing,
    Is(Source),
}
derust_holding::holds_nothing!(Choice);

impl Choice {
    pub fn or(self, other: Choice) -> Choice {
        match self {
            Choice::Undecided => other,
            _ => self,
        }
    }
}

impl From<Option<Source>> for Choice {
    fn from(by: Option<Source>) -> Self {
        by.map_or(Choice::Nothing, Choice::Is)
    }
}

/// A verdict, and for a goal about a trait what it was chosen by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Outcome {
    pub verdict: Verdict,
    pub choice: Choice,
}

/// What stands without an answer while a body is read, because the body itself defines it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Own {
    Opaque(OpaqueId),
    Coroutine(CoroutineId),
}

/// What a caller, mostly a test, may choose. The defaults are for bodies.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    /// How deep goals may be nested: `Items::recursion_limit`, but four times as deep as in rustc, as that accepts some programs only because it
    /// asked a shallower question first.
    pub limit: u16,
    /// Steps allowed, against searches without end.
    pub fuel: u64,
    /// Lifetimes in the types of the question were erased, also those that each call of a closure chooses: that they
    /// fit has been checked in the body that has them, so an erased one is any.
    pub erased_is_any: bool,
    /// Look at what the crate sees even for goals without variables. The answer then is good for that crate only.
    pub strict_view: bool,
    /// For tests: do not use what is known already.
    pub use_known: bool,
    /// For tests: keep only the bounds that a goal can come to.
    pub cut_bounds: bool,
    /// For tests: as if this impl were not there.
    pub without: Option<ImplId>,
    /// Gets each step, line by line.
    pub trace: Option<fn(&str)>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            limit: 512,
            fuel: 1_000_000,
            strict_view: false,
            erased_is_any: false,
            use_known: true,
            cut_bounds: true,
            without: None,
            trace: None,
        }
    }
}

/// How much was done, for tests and measurements.
#[derive(Default, Clone, Debug)]
pub struct Counts {
    pub steps: u64,
    /// Goals for which a candidate was looked for.
    pub searched: u64,
    /// Impls looked at for them, and those whose head fits.
    pub looked: u64,
    pub fit: u64,
    /// Candidates tried out, because there were several.
    pub trials: u64,
    /// Answers that were known, those read off a type, and those worked out.
    pub hits: u64,
    pub marked: u64,
    pub worked: u64,
    /// Proofs gone over again for their lifetimes.
    pub replays: u64,
    /// Goals of a body whose form had been asked before.
    pub remembered: u64,
    pub gaps: FxHashMap<Gap, u64>,
}

impl std::ops::AddAssign<&Counts> for Counts {
    fn add_assign(&mut self, other: &Counts) {
        self.steps += other.steps;
        self.searched += other.searched;
        self.looked += other.looked;
        self.fit += other.fit;
        self.trials += other.trials;
        self.hits += other.hits;
        self.marked += other.marked;
        self.worked += other.worked;
        self.replays += other.replays;
        self.remembered += other.remembered;
        for (&gap, n) in &other.gaps {
            *self.gaps.entry(gap).or_default() += n;
        }
    }
}

/// What the solver met and does not handle, or could not find. An answer that such a thing led to is a guess.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Gap {
    AsyncClosure,
    AutoTraitOfOddType,
    BuiltInAssocType,
    HiddenTypeUnknown,
    ImplWithoutItem,
    NestedTooDeep,
    /// `TransmuteFrom`, `Field` or `TryAsDyn`.
    OddTrait,
    OutOfFuel,
    PredicateNotCovered,
    UnknownAssoc,
    UnknownFunction,
    UnknownTrait,
    UnknownType,
    UpcastUnderFor,
    ValueNotWorkedOut,
}

/// The lowest of the goals being worked on that was asked within itself, by its place in the stack of these; or none
/// was.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Lowest(Option<usize>);

impl Lowest {
    fn include(&mut self, other: Lowest) {
        self.0 = match (self.0, other.0) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }
    fn is_below(self, place: usize) -> bool {
        self.0.is_some_and(|lowest| lowest < place)
    }
}

/// The goals above one that is worked on, so that a goal is found that is asked within itself.
#[derive(Debug)]
struct Above {
    goal: Term,
    /// The goal as it was before anything was learned below it.
    form: Term,
    env: EnvId,
    above: Option<Rc<Above>>,
}

/// A goal that is still to be looked at.
#[derive(Clone, Debug)]
pub struct Pending {
    pub goal: Term,
    pub env: EnvId,
    depth: u16,
    /// Its associated types are not yet replaced by what they stand for.
    is_raw: bool,
    above: Option<Rc<Above>>,
    /// Placeholders from this number on are of the goal's own `for`: they must not equal anything outside.
    floor: Option<u32>,
    /// Those below this number belong to a `for` around it, and a lifetime that it left out may have been one of them.
    under: u32,
}

impl Pending {
    pub fn new(goal: Term, env: EnvId) -> Self {
        Pending { goal, env, depth: 0, is_raw: true, above: None, floor: None, under: 0 }
    }
    /// The same goal, as one that others have led to so many levels deep.
    pub(crate) fn at_depth(self, depth: u16) -> Self {
        Pending { depth, ..self }
    }
    /// One whose associated types are replaced already.
    fn normalized(goal: Term, env: EnvId) -> Self {
        Pending { is_raw: false, ..Self::new(goal, env) }
    }
    /// Another goal at the same place.
    fn with(&self, goal: Term) -> Self {
        Pending { goal, is_raw: true, ..self.clone() }
    }
    /// A goal that this one leads to.
    fn nested(&self, goal: Term) -> Self {
        Pending { goal, depth: self.depth + 1, is_raw: true, ..self.clone() }
    }
    /// To be tried again later. Its associated types are replaced by now.
    fn waiting(self, goal: Term) -> Self {
        Pending { goal, is_raw: false, ..self }
    }
    fn deeper(&self) -> Self {
        Pending { depth: self.depth + 1, ..self.clone() }
    }
}

/// How lifetimes are treated at the moment.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Lifetimes {
    /// They are left out: every free one is `Erased`.
    Erased,
    /// Within `for<..>`: each has a variable, and what must equal what is noted.
    Related,
    /// A proof is gone over once more with the lifetimes as they are written.
    Replayed,
}

/// Asks, for one body after the other. It belongs to one thread, has the variables of the body, and keeps nothing for
/// the project: that is in `Items::known`.
///
/// It goes as deep as the types and proofs do, so its thread needs a large stack: `STACK`.
pub struct Asker<'w, I> {
    pub(crate) items: Rows<'w, I>,
    pub terms: Terms<'w>,
    rules: Rules,
    mode: Mode,
    pub settings: Settings,
    /// What the crate that asks sees; `None`: all.
    pub sees: Option<&'w Crates>,
    /// Where an associated or opaque type must outlive a lifetime, that is told of the type, and not of what it names.
    pub keeps_aliases: bool,
    /// Opaque types and coroutines that the body defines.
    pub own: Vec<Own>,
    /// Opaque types to which the body gives the hidden one, as calls of its own function name them, each with the
    /// variable for what is behind it.
    pub hidden: Vec<(Term, Term)>,
    /// When impls are compared: the crate that asks.
    here: Option<CrateId>,

    variables: Variables,
    for_lifetimes: ForLifetimes,
    lifetimes: Lifetimes,
    /// How many pairs `unify` has looked at, and once there are many, which.
    unified: (u32, FxHashSet<(Term, Term)>),
    /// The last `settle` could not decide.
    is_stuck: bool,

    search: Search,
    /// Proofs that are gone over for their lifetimes, each within the one before.
    replayed: Vec<(Term, EnvId)>,
    /// Which of them the innermost one rests on.
    replays_rest_on: Lowest,
    forms: Forms,
    /// Only the verdict and the bindings are of interest, not the nested goals that are left.
    verdict_only: bool,
    /// How the first goal of the last attempt was chosen, and whether that goal is still to come.
    first: Choice,
    wants_first: bool,
    /// The next `for<..>` is the question itself.
    in_for: bool,
    /// The goal has just come out of a `for<..>`, so it is not asked as one without variables.
    is_direct: bool,
    /// How many searches are within each other now.
    nesting: u32,
    /// Something ran too deep since the goals above asked.
    ran_deep: bool,
    /// How many steps are left for what is asked now, once a branch of it has gone as deep as it may.
    left_after_deep: Option<u32>,
    pub counts: Counts,
}

/// Enough for the stack of a thread that asks. Only what is used of it takes memory.
pub const STACK: usize = 1 << 30;
/// How many searches may be within each other, whatever their depth is.
const NESTING: u32 = 1500;

impl<'w, I: Items> Asker<'w, I> {
    pub fn new(items: &'w I, rules: Rules, mode: Mode) -> Self {
        Asker {
            items: Rows::new(items),
            terms: Terms::with_notes(items.terms(), items.notes()),
            rules,
            mode,
            settings: Settings { limit: 4 * items.recursion_limit(), ..Settings::default() },
            sees: None,
            keeps_aliases: false,
            own: vec![],
            hidden: vec![],
            here: None,
            variables: Variables::default(),
            for_lifetimes: ForLifetimes::default(),
            lifetimes: Lifetimes::Erased,
            unified: Default::default(),
            is_stuck: false,
            search: Search::default(),
            replayed: vec![],
            replays_rest_on: Lowest::default(),
            forms: Forms::default(),
            verdict_only: false,
            first: Choice::Undecided,
            wants_first: false,
            in_for: false,
            is_direct: false,
            nesting: 0,
            ran_deep: false,
            left_after_deep: None,
            counts: Counts::default(),
        }
    }
    /// Whether each answer notes what it has read, and this asker what it has read itself. For a process that takes in
    /// edits.
    pub fn note_reads(&mut self, on: bool) {
        self.items.switch(on);
    }
    /// Makes a mistake on purpose, for a test.
    pub fn plant(&mut self, trial: Trial) {
        self.items.trial = trial;
    }
    /// What was read since this was called last, outside of answers and with the answers that were used, each once.
    pub fn take_reads(&mut self) -> Box<[Read]> {
        self.items.take_since(0, &[Some(Read::own()), Some(Read::late())])
    }

    /// Ready for the next body of the same crate, with nothing left of the last one but the memory that it used.
    pub fn next_body(&mut self) {
        self.terms.clear();
        self.own.clear();
        self.hidden.clear();
        self.variables.clear();
        self.for_lifetimes.clear();
        self.search.clear();
        self.forms.clear();
        self.items.clear();
        self.first = Choice::Undecided;
        self.ran_deep = false;
        self.left_after_deep = None;
        self.counts = Counts::default();
    }

    pub(crate) fn here(&self) -> Option<CrateId> {
        self.here
    }
    pub(crate) fn set_here(&mut self, here: CrateId) {
        self.here = Some(here);
    }
    pub(crate) fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
    }

    pub(crate) fn gap(&mut self, what: Gap) {
        *self.counts.gaps.entry(what).or_default() += 1;
    }
    fn trace(&self, what: impl FnOnce(&Self) -> String) {
        if let Some(say) = self.settings.trace {
            say(&what(self));
        }
    }
    fn show(&self, term: Term) -> String {
        self.terms.show(term, &|item| self.items.name(item))
    }

    // ---- small things that are asked everywhere

    fn is_replaying(&self) -> bool {
        self.lifetimes == Lifetimes::Replayed
    }
    /// Whether lifetimes have variables at the moment.
    fn relates_lifetimes(&self) -> bool {
        self.lifetimes != Lifetimes::Erased
    }
    fn begin_to_relate(&mut self) {
        self.lifetimes = self.lifetimes.max(Lifetimes::Related);
    }
    /// The form of a declared term that is used at the moment.
    fn form_of(&self, scheme: Scheme) -> Term {
        if self.relates_lifetimes() {
            scheme.written
        } else {
            scheme.erased
        }
    }
    fn is_type_var(&self, term: Term) -> bool {
        matches!(self.terms.kind(term), Kind::TypeVar(_))
    }
    /// Does this with interest only in the verdict and in what gets bound, not in the nested goals that are left.
    fn for_the_verdict<X>(&mut self, f: impl FnOnce(&mut Self) -> X) -> X {
        let before = std::mem::replace(&mut self.verdict_only, true);
        let result = f(self);
        self.verdict_only = before;
        result
    }
    pub(crate) fn sized_goal(&mut self, of: Term) -> Term {
        let sized = self.items.lang().sized.expect("the trait `Sized`");
        self.terms.make(Kind::Trait(sized), &[of])
    }
    /// The children of a term, to be used while other terms are made.
    fn children_of(&self, term: Term) -> Vec<Term> {
        self.terms.children(term).to_vec()
    }
}

/// A table that one large body has blown up is not kept: emptying it would cost every later body.
fn empty<A, B>(table: &mut FxHashMap<A, B>) {
    const KEPT: usize = 2000;
    if table.capacity() > KEPT {
        *table = FxHashMap::default();
    } else {
        table.clear();
    }
}

/// What parts of a type were replaced by.
type Replaced = crate::few::FewMap<Term, Term, 6>;
