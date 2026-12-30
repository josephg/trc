//! Questions with inference variables that wait, for one body. A question is kept as it was asked, and asked again from
//! the start when one of its variables has become known; what nested goals of the same form came to is remembered by
//! the `Asker`.
use crate::{ids::*, items::*, known::*, solve::*, term::*};
use std::{cmp::Reverse, collections::BinaryHeap};

/// A question of a body, by the order in which they were asked.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct QuestionId(u32);

impl QuestionId {
    fn place(self) -> usize {
        self.0 as usize
    }
}

/// A question, and what is known of its answer.
#[derive(Debug)]
pub struct Waiting {
    /// As it stood when it was last tried.
    pub goal: Term,
    pub env: EnvId,
    pub verdict: Verdict,
    /// For a goal about a trait.
    pub choice: Choice,
    is_ready: bool,
    /// Tries that moved something, each of which costs a level of depth.
    moves: u16,
}

/// What `Open::relate` came to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Related {
    /// It holds, or will if what is still open turns out right: that waits as questions of its own.
    Holds,
    /// The types fit, and what was open is bound, but a `for<..>` is not general enough, as in `fn(&'static u8)` for
    /// `for<'a> fn(&'a u8)`. The program is refused (E0308) if this is kept. What to do within a try is for the caller
    /// to say, as in rustc 1.101:
    /// - If one function pointer is coerced to another, and in the arms of a `match` that are function pointers, it is
    ///   a no.
    /// - In method lookup it is a no: another method may be found.
    /// - If it stands within another type, coercions and arms go on as if it held, and the borrow checker refuses it.
    ///   So the
    ///   next way, such as `Deref`, is not tried: else wrong programs would be accepted.
    NotGeneral,
    /// The types do not fit. Nothing is bound.
    No,
}

/// A question that waits for a variable, in the list of all that do.
#[derive(Clone, Copy)]
struct Link {
    variable: u32,
    id: QuestionId,
    /// Where the one stands that was entered before this one.
    before: Option<u32>,
}

/// A try that has begun, and how things stood then. It ends by `Open::keep` or `Open::undo`, the last one first: one
/// that is forgotten would leave bindings that may not hold, so it panics when it is dropped.
#[must_use]
pub struct Try {
    /// How many are around it.
    depth: u32,
    has_ended: bool,
    asker: Mark,
    questions: usize,
    links: usize,
    too_deep: Option<QuestionId>,
}

impl Drop for Try {
    fn drop(&mut self) {
        assert!(self.has_ended || std::thread::panicking(), "a try was neither kept nor undone");
    }
}

#[derive(Default)]
pub struct Open {
    all: Vec<Waiting>,
    /// By variable: where in `links` the last question stands that waits for it.
    under: Vec<Option<u32>>,
    links: Vec<Link>,
    /// How many bindings have been looked at.
    seen: usize,
    ready: BinaryHeap<Reverse<QuestionId>>,
    /// The question that was too deep, which is an error (E0275). Nothing goes on after it: many questions may hang on
    /// the same endless types, and each would go on where the last one stopped.
    too_deep: Option<QuestionId>,
    /// How often a question was tried.
    pub tries: u64,
    /// How many tries are within each other now.
    depth: u32,
    variables: Vec<u32>,
}

impl Open {
    pub fn all(&self) -> &[Waiting] {
        &self.all
    }
    pub fn get(&self, id: QuestionId) -> &Waiting {
        &self.all[id.place()]
    }
    pub fn too_deep(&self) -> Option<QuestionId> {
        self.too_deep
    }
    /// How many questions are open.
    pub fn count_open(&self) -> usize {
        self.all.iter().filter(|w| w.verdict == Verdict::Maybe).count()
    }
    /// Ready for the next body, with the memory of this one.
    pub fn clear(&mut self) {
        self.all.clear();
        self.under.clear();
        self.links.clear();
        self.ready.clear();
        self.seen = 0;
        self.too_deep = None;
        self.depth = 0;
    }

    /// Asks. A question without variables is answered at once, any other waits for the next `run`.
    pub fn add<I: Items>(&mut self, a: &mut Asker<I>, goal: Term, env: EnvId) -> QuestionId {
        let known = if self.too_deep.is_none() {
            a.known(goal, env)
        } else {
            None
        };
        self.add_known(goal, env, known)
    }
    /// The same for a question of which the caller has asked `Asker::known`.
    pub fn add_known(&mut self, goal: Term, env: EnvId, known: Option<Outcome>) -> QuestionId {
        let id = self.enter(goal, env, known);
        if known.is_none() {
            self.all[id.place()].is_ready = true;
            self.ready.push(Reverse(id));
        }
        id
    }
    fn enter(&mut self, goal: Term, env: EnvId, known: Option<Outcome>) -> QuestionId {
        let id = QuestionId(self.all.len() as u32);
        let Outcome { verdict, choice } =
            known.unwrap_or(Outcome { verdict: Verdict::Maybe, choice: Choice::Undecided });
        self.all.push(Waiting { goal, env, verdict, choice, is_ready: false, moves: 0 });
        if verdict == Verdict::TooDeep {
            self.too_deep = Some(id);
        }
        id
    }

    /// Demands that `sub` is a subtype of `sup`. If one of them is known, the other has the same shape from now on; two
    /// open ones are not made one, but wait until one is known.
    ///  At the end of a body rustc 1.101 does nothing special for two that are still open: when variables that `!` came
    /// to have become `!`, and numbers `i32` and `f64`, it goes on with what waits (`run`), and what then waits still
    /// is E0282.
    pub fn relate<I: Items>(&mut self, a: &mut Asker<I>, sub: Term, sup: Term, env: EnvId) -> Related {
        let (mut sub, mut sup) = (a.resolve(sub), a.resolve(sup));
        // What waits may know one of them by now, as rustc finds out before it looks at a type that is open.
        if (a.terms.has(sub, Flags::VAR) || a.terms.has(sup, Flags::VAR)) && self.depth == 0 && self.has_news(a) {
            self.run(a);
            (sub, sup) = (a.resolve(sub), a.resolve(sup));
        }
        if sub == sup {
            return Related::Holds;
        }
        let mut compared = None;
        a.trying_to(|a| {
            compared = a.compare_types(sub, sup);
            compared.is_some()
        });
        let Some(Compared { open, is_general }) = compared else {
            return Related::No;
        };
        for goal in open {
            // `Er<?a, u8>` and `Er<?b, ?b>`: what stands further behind has told `?b` since.
            if a.resolve(goal) != goal {
                self.add_known(goal, env, None);
                continue;
            }
            let id = self.enter(goal, env, None);
            self.list(a, id);
        }
        if is_general {
            Related::Holds
        } else {
            Related::NotGeneral
        }
    }

    // ---- trying

    /// Does this and then takes back everything that it bound, and all questions that it asked. Questions that wait
    /// must not be looked at meanwhile, so `run` refuses: it comes before the try, if a type is still open.
    pub fn trying<I: Items, X>(&mut self, a: &mut Asker<I>, f: impl FnOnce(&mut Self, &mut Asker<I>) -> X) -> X {
        let begun = self.begin(a);
        let result = f(self, a);
        self.undo(a, begun);
        result
    }
    /// Does this, and takes back everything that it bound and asked if it says no.
    pub fn trying_to<I: Items>(&mut self, a: &mut Asker<I>, f: impl FnOnce(&mut Self, &mut Asker<I>) -> bool) -> bool {
        let begun = self.begin(a);
        let holds = f(self, a);
        if holds {
            self.keep(begun);
        } else {
            self.undo(a, begun);
        }
        holds
    }
    /// The same in two halves, for who has more to take back than the solver knows of, and so a closure of his own.
    pub fn begin<I: Items>(&mut self, a: &Asker<I>) -> Try {
        let begun = Try {
            asker: a.mark(),
            questions: self.all.len(),
            links: self.links.len(),
            too_deep: self.too_deep,
            depth: self.depth,
            has_ended: false,
        };
        self.depth += 1;
        begun
    }
    /// What was bound and asked since stays.
    pub fn keep(&mut self, begun: Try) {
        self.end(begun);
    }
    fn end(&mut self, mut begun: Try) {
        assert_eq!(begun.depth + 1, self.depth, "tries end in the wrong order");
        self.depth = begun.depth;
        begun.has_ended = true;
    }
    /// Takes back what was bound and asked since. What was read stays noted, as a "no" rests on it.
    pub fn undo<I: Items>(&mut self, a: &mut Asker<I>, begun: Try) {
        a.undo(begun.asker);
        if self.all.len() == begun.questions {
            return self.end(begun);
        }
        for link in self.links.drain(begun.links..).rev() {
            self.under[link.variable as usize] = link.before;
        }
        self.all.truncate(begun.questions);
        self.ready.retain(|Reverse(id)| id.place() < begun.questions);
        self.too_deep = begun.too_deep;
        self.end(begun);
    }

    pub fn still_open(&self) -> Vec<QuestionId> {
        let all = (0..self.all.len() as u32).map(QuestionId);
        all.filter(|id| self.get(*id).verdict == Verdict::Maybe).collect()
    }

    /// Whether anything was asked or bound since the last `run`.
    #[inline]
    pub fn has_news<I: Items>(&self, a: &Asker<I>) -> bool {
        self.too_deep.is_none() && (self.seen < a.bound().len() || !self.ready.is_empty())
    }
    /// Goes on with every question that something happened to, oldest first, until nothing moves.
    pub fn run<I: Items>(&mut self, a: &mut Asker<I>) {
        assert!(self.depth == 0, "what is bound within a try may be taken back, so no question may rest on it");
        while self.too_deep.is_none() {
            while let Some(&variable) = a.bound().get(self.seen) {
                self.seen += 1;
                self.wake(variable);
            }
            let Some(Reverse(id)) = self.ready.pop() else { break };
            self.go_on(a, id);
        }
    }
    /// A variable is bound. One that now stands for another is waited for no more: the questions wait for the other.
    fn wake(&mut self, variable: u32) {
        let mut next = self.under.get_mut(variable as usize).and_then(Option::take);
        while let Some(place) = next {
            let Link { id, before, .. } = self.links[place as usize];
            let waiting = &mut self.all[id.place()];
            if waiting.verdict == Verdict::Maybe && !waiting.is_ready {
                waiting.is_ready = true;
                self.ready.push(Reverse(id));
            }
            next = before;
        }
    }
    fn go_on<I: Items>(&mut self, a: &mut Asker<I>, id: QuestionId) {
        let w = &mut self.all[id.place()];
        w.is_ready = false;
        w.goal = a.resolve(w.goal);
        // All its variables are known by now, as is mostly so: it is one that the project knows.
        if let Some(known) = a.known_at(w.goal, w.env, w.moves) {
            w.verdict = known.verdict;
            w.choice = known.choice.or(w.choice);
            if w.verdict == Verdict::TooDeep {
                self.too_deep = Some(id);
            }
            return;
        }
        if let Some(variable) = a.waits_for(w.goal) {
            a.unbound(variable, &mut self.variables);
            return self.wait(id);
        }
        self.tries += 1;
        let (bound, variables, lifetimes) = (a.bound().len(), a.variables(), a.lifetime_variables());
        let p = Pending::new(w.goal, w.env).at_depth(w.moves);
        let outcome = a.try_goal(p, w.choice);
        a.end_of_try(lifetimes);
        (w.verdict, w.choice) = (outcome.verdict, outcome.choice);
        match w.verdict {
            Verdict::Yes | Verdict::No => {}
            Verdict::TooDeep => self.too_deep = Some(id),
            Verdict::Maybe => {
                if a.has_moved(bound, variables) {
                    w.moves = w.moves.saturating_add(a.cost_of_move());
                }
                self.list(a, id);
            }
        }
    }
    /// Lets a question wait for each of its variables.
    fn list<I: Items>(&mut self, a: &mut Asker<I>, id: QuestionId) {
        let w = &mut self.all[id.place()];
        w.goal = a.resolve(w.goal);
        a.unbound(w.goal, &mut self.variables);
        self.wait(id);
    }
    /// Notes the question under each of `variables`.
    fn wait(&mut self, id: QuestionId) {
        for variable in self.variables.drain(..) {
            if self.under.len() <= variable as usize {
                self.under.resize(variable as usize + 1, None);
            }
            let before = self.under[variable as usize].replace(self.links.len() as u32);
            self.links.push(Link { variable, id, before });
        }
    }

    /// The questions that wait for this unbound variable, or for one that is a subtype or supertype of it, as they
    /// stand, oldest first.
    pub fn waiting_for<I: Items>(&mut self, a: &mut Asker<I>, variable: Term) -> Vec<Term> {
        let found = self.numbers_waiting_for(a, variable);
        found.into_iter().map(|id| a.resolve(self.get(id).goal)).collect()
    }
    /// The same, but in place of a question that only an impl can answer, what that impl demands, and so on. What is
    /// expected of a closure is read from it.
    pub fn demands_on<I: Items>(&mut self, a: &mut Asker<I>, variable: Term) -> Vec<Term> {
        let found = self.numbers_waiting_for(a, variable);
        found.into_iter().flat_map(|id| self.demands_of(a, id)).collect()
    }
    /// What the impls demand that alone can answer a question: itself if there is no such impl.
    pub fn demands_of<I: Items>(&self, a: &mut Asker<I>, id: QuestionId) -> Vec<Term> {
        let w = self.get(id);
        a.demands_behind(w.goal, w.env, w.choice)
    }
    fn numbers_waiting_for<I: Items>(&mut self, a: &mut Asker<I>, variable: Term) -> Vec<QuestionId> {
        self.run(a);
        let mut variables = vec![a.shallow(variable)];
        let mut found: Vec<QuestionId> = vec![];
        let mut next = 0;
        while let Some(&variable) = variables.get(next) {
            next += 1;
            let Kind::TypeVar(i) = a.terms.kind(variable) else {
                continue;
            };
            let mut place = self.under.get(i as usize).copied().flatten();
            while let Some(link) = place.map(|place| self.links[place as usize]) {
                place = link.before;
                let question = self.get(link.id);
                if question.verdict != Verdict::Maybe || found.contains(&link.id) {
                    continue;
                }
                found.push(link.id);
                if a.terms.kind(question.goal) == Kind::Subtype {
                    let sides = [0, 1].map(|side| a.shallow(a.terms.child(question.goal, side)));
                    variables.extend(sides.into_iter().filter(|side| !variables.contains(side)).collect::<Vec<_>>());
                }
            }
        }
        found.sort();
        found
    }

    /// For tests: asks all that wait once more, and counts those that move although nobody has woken them.
    pub fn count_missed<I: Items>(&mut self, a: &mut Asker<I>) -> u64 {
        if self.too_deep.is_some() {
            return 0;
        }
        let mut missed = 0;
        for id in (0..self.all.len() as u32).map(QuestionId) {
            let Waiting { verdict, goal, .. } = self.all[id.place()];
            if verdict != Verdict::Maybe {
                continue;
            }
            let before = a.resolve(goal);
            self.go_on(a, id);
            let after = self.get(id);
            if after.verdict != Verdict::Maybe || a.resolve(after.goal) != before {
                missed += 1;
                self.run(a);
            }
        }
        missed
    }
}
