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
    Holds,
    No,
    /// Two types are still open.
    Waits(QuestionId),
}

/// Where a list in `Open::links` goes on.
type Link = Option<u32>;

#[derive(Default)]
pub struct Open {
    all: Vec<Waiting>,
    /// By variable: the last entry in `links` of a question that waits for it.
    under: Vec<Link>,
    /// A question, and the entry before this one for the same variable.
    links: Vec<(QuestionId, Link)>,
    /// How many bindings have been looked at.
    seen: usize,
    ready: BinaryHeap<Reverse<QuestionId>>,
    /// The question that was too deep, which is an error (E0275). Nothing goes on after it: many questions may hang on
    /// the same endless types, and each would go on where the last one stopped.
    too_deep: Option<QuestionId>,
    /// How often a question was tried.
    pub tries: u64,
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
    /// open ones are not made one, but wait: see `join`. If it says no, nothing is bound.
    pub fn relate<I: Items>(&mut self, a: &mut Asker<I>, sub: Term, sup: Term, env: EnvId) -> Related {
        let (sub, sup) = (a.resolve(sub), a.resolve(sup));
        if sub == sup {
            return Related::Holds;
        }
        let goal = a.terms.make(Kind::Subtype, &[sub, sup]);
        let mut verdict = Verdict::Maybe;
        a.trying_to(|a| {
            verdict = a.try_goal(Pending::new(goal, env), Choice::Undecided).verdict;
            verdict != Verdict::No
        });
        match verdict {
            Verdict::Yes => Related::Holds,
            Verdict::No => Related::No,
            Verdict::Maybe | Verdict::TooDeep => {
                let id = self.enter(goal, env, None);
                self.list(a, id);
                Related::Waits(id)
            }
        }
    }
    /// At the end of a body, when nothing more will be known: types of which one is a subtype of the other, and both of
    /// them still open, become one.
    pub fn join<I: Items>(&mut self, a: &mut Asker<I>) {
        self.run(a);
        for i in 0..self.all.len() {
            let Waiting { goal, verdict, .. } = self.all[i];
            if verdict == Verdict::Maybe && a.terms.kind(goal) == Kind::Subtype {
                let [sub, sup] = [0, 1].map(|side| a.terms.child(goal, side));
                // Whether that can be is seen when the question is tried again.
                a.trying_to(|a| a.unify(sub, sup));
            }
        }
        self.run(a);
    }

    /// Whether anything was asked or bound since the last `run`.
    #[inline]
    pub fn has_news<I: Items>(&self, a: &Asker<I>) -> bool {
        self.too_deep.is_none() && (self.seen < a.bound().len() || !self.ready.is_empty())
    }
    /// Goes on with every question that something happened to, oldest first, until nothing moves.
    pub fn run<I: Items>(&mut self, a: &mut Asker<I>) {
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
        while let Some(link) = next {
            let (id, before) = self.links[link as usize];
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
            let variable = variable as usize;
            if self.under.len() <= variable {
                self.under.resize(variable + 1, None);
            }
            self.links.push((id, self.under[variable]));
            self.under[variable] = Some(self.links.len() as u32 - 1);
        }
    }

    /// The questions that wait for this unbound variable, as they stand, oldest first.
    pub fn waiting_for<I: Items>(&mut self, a: &mut Asker<I>, variable: Term) -> Vec<Term> {
        self.run(a);
        let Kind::TypeVar(i) = a.terms.kind(a.shallow(variable)) else {
            return vec![];
        };
        let mut found: Vec<QuestionId> = vec![];
        let mut next = self.under.get(i as usize).copied().flatten();
        while let Some(link) = next {
            let (id, before) = self.links[link as usize];
            if self.get(id).verdict == Verdict::Maybe && !found.contains(&id) {
                found.push(id);
            }
            next = before;
        }
        found.sort();
        found.into_iter().map(|id| a.resolve(self.get(id).goal)).collect()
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
