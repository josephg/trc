//! Goals without inference variables: each has one answer for the project, unless it hangs on what the asking body
//! defines.
use super::{assoc::Projected, empty, select::Selected, Asker, Choice, Lifetimes, Lowest, Own, Pending, Relation};
use crate::{
    env::Envs,
    heads::Head,
    ids::*,
    items::*,
    known::*,
    reads::{Read, ReadKind},
    term::*,
    terms::Terms,
    trial::Mistake,
};
use rustc_hash::FxHashMap;

/// A question that `Asker::ask` can answer: about a trait, also under `for<..>`, about what an associated type stands
/// for, or whether a type makes sense; without inference variables.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Question(Term);

impl Question {
    /// `None`: `goal` is something else, or has variables. An associated type is itself the question for its value;
    /// `A == B` is none.
    pub fn new(terms: &Terms, goal: Term) -> Option<Question> {
        use Kind::*;
        let is_one = matches!(terms.kind(goal), Trait(_) | NotTrait(_) | ForAll(_) | Assoc(_) | WellFormed);
        (is_one && !goal.is_local()).then_some(Question(goal))
    }
    pub fn goal(self) -> Term {
        self.0
    }
}

/// A goal under these bounds.
type Asked = (Term, EnvId);

/// What is being worked out.
pub(super) struct Search {
    stack: Vec<Asked>,
    /// Answers that rest on a goal which is still on the stack.
    provisional: FxHashMap<Asked, Provisional>,
    /// For the goal that is worked on.
    lowest: Lowest,
    /// Levels of nested questions below the one that is worked on.
    height: u16,
    /// Answers that hang on what the body itself defines, or that hold for this asker alone, and the levels that were
    /// allowed.
    own: FxHashMap<Asked, OwnAnswer>,
}

struct OwnAnswer {
    found: Found,
    /// The levels that were allowed.
    allowed: u16,
    /// It gets no number, so whoever relies on it has read all that it has: this stands for it.
    read: Option<Read>,
}

struct Provisional {
    found: Found,
    lowest: Lowest,
    /// No choice was made on the way.
    is_plain: bool,
    read: Option<Read>,
}

impl Default for Search {
    fn default() -> Self {
        Search {
            stack: vec![],
            provisional: FxHashMap::default(),
            lowest: Lowest::default(),
            height: 0,
            own: FxHashMap::default(),
        }
    }
}

impl Search {
    pub fn clear(&mut self) {
        empty(&mut self.own);
        empty(&mut self.provisional);
    }
    pub fn depth(&self) -> usize {
        self.stack.len()
    }
}

/// What a search leaves aside while it works on a goal that has nothing to do with it.
struct Aside {
    lowest: Lowest,
    height: u16,
    /// How much was read before.
    reads: usize,
    relations: Vec<Relation>,
    lifetimes: Lifetimes,
    placeholders: u32,
    first: Choice,
    verdict_only: bool,
    ran_deep: bool,
}

impl<'w, I: Items> Asker<'w, I> {
    pub(crate) fn table(&self) -> &'w Known {
        self.items.known(self.rules, self.mode)
    }
    /// Whoever uses something that is late is late himself.
    pub(super) fn hand_up(&self, is_late: bool) {
        if is_late && !self.items.trial.has(Mistake::LateUnsaid) {
            self.items.note(Read::late());
        }
    }
    /// Of an answer in the table that is used now.
    fn note_answer(&self, id: AnswerId) {
        self.items.note(Read::answer(Known::index(self.rules, self.mode), id));
    }
    /// Only those bounds that a goal can come to.
    pub fn cut_env(&self, goal: Term, env: EnvId) -> EnvId {
        if env == Envs::EMPTY || !self.settings.cut_bounds {
            return env;
        }
        self.items.envs().cut_to(self.items.terms(), env, self.terms.node(goal).params)
    }
    /// Whether the goal names something that the body itself defines.
    pub fn is_about_own(&self, goal: Term) -> bool {
        if self.own.is_empty() {
            return false;
        }
        let mut found = false;
        self.terms.visit(goal, &mut |t| {
            found |= match self.terms.kind(t) {
                Kind::Opaque(id) => self.own.contains(&Own::Opaque(id)),
                Kind::Coroutine(id) | Kind::Witness(id) => self.own.contains(&Own::Coroutine(id)),
                _ => false,
            };
            !found
        });
        found
    }

    /// The number of the answer to a goal about a trait if it is a plain yes, for who does not want to know by what.
    #[inline]
    pub fn known_yes(&self, goal: Term, env: EnvId) -> Option<AnswerId> {
        const ODD: Flags = Flags::ASSOC.or(Flags::OPAQUE).or(Flags::PLACEHOLDER);
        let settings = &self.settings;
        let is_odd = self.relates_lifetimes() || !self.own.is_empty() || self.mode == Mode::Overlap;
        if goal.is_local() || is_odd || !settings.use_known || settings.limit < Known::LOW {
            return None;
        }
        let node = self.terms.node(goal);
        if node.flags.any_of(ODD) || !matches!(node.kind, Kind::Trait(_)) {
            return None;
        }
        let known = self.table().yes(self.items.notes(), goal, self.cut_env(goal, env));
        if let Some(id) = known {
            self.note_answer(id);
        }
        known
    }

    /// The one answer to a question.
    pub fn ask(&mut self, question: Question, env: EnvId) -> Found {
        self.answer(question.0, env, 0)
    }
    /// The same within a search. `goal` is one of those that `Question` allows.
    pub(crate) fn answer(&mut self, goal: Term, env: EnvId, depth: u16) -> Found {
        debug_assert!(Question::new(&self.terms, goal).is_some());
        let env = self.cut_env(goal, env);
        if !self.terms.has(goal, Flags::PLACEHOLDER) {
            return self.answer_plain(goal, env, depth);
        }
        // Placeholders are numbered by first use, so that equal questions are equal.
        let mut old = vec![];
        self.terms.visit(goal, &mut |t| {
            if matches!(self.terms.kind(t), Kind::Placeholder(_)) && !old.contains(&t) {
                old.push(t);
            }
            self.terms.has(t, Flags::PLACEHOLDER)
        });
        let new: Vec<Term> = (0..old.len() as u32)
            .map(|i| self.terms.make(Kind::Placeholder(i), &[]))
            .collect();
        let goal = swap_placeholders(&mut self.terms, goal, &old, &new);
        let mut found = self.answer_plain(goal, env, depth);
        found.value = found.value.map(|value| swap_placeholders(&mut self.terms, value, &new, &old));
        found
    }

    fn answer_plain(&mut self, goal: Term, env: EnvId, depth: u16) -> Found {
        let key = (goal, env);
        // What holds only for this asker does not go into the table of the project. So answers in `Mode::Overlap`,
        // which counts impls that nobody has written, never get there.
        let is_own = self.mode == Mode::Overlap || self.is_about_own(goal);
        let left = self.settings.limit.saturating_sub(depth);
        if let Some(found) = self.look_up(key, is_own, left) {
            return found;
        }
        let without_reason = |verdict| Found { verdict, by: None, value: None, height: 0 };
        if let Some(&Provisional { found, lowest, read, .. }) = self.search.provisional.get(&key) {
            if !self.items.trial.has(Mistake::CycleForgets) {
                self.items.note_some(read);
            }
            self.search.lowest.include(lowest);
            self.search.height = self.search.height.max(found.height);
            return found;
        }
        if let Some(i) = self.search.stack.iter().rposition(|asked| *asked == key) {
            self.search.lowest.include(Lowest(Some(i)));
            if matches!(self.terms.kind(goal), Kind::Assoc(_)) {
                self.note_costly();
            }
            let all_hold = self.search.stack[i..].iter().all(|&(goal, _)| self.is_coinductive(goal));
            let holds = all_hold && matches!(self.terms.kind(goal), Kind::Trait(_) | Kind::ForAll(_));
            return without_reason(if holds { Verdict::Yes } else { Verdict::TooDeep });
        }
        if depth > self.settings.limit {
            self.note_deep();
            return without_reason(Verdict::TooDeep);
        }
        self.work_out(key, is_own, depth, left)
    }

    /// What is known already.
    fn look_up(&mut self, (goal, env): Asked, is_own: bool, left: u16) -> Option<Found> {
        if !self.settings.use_known {
            return None;
        }
        let (found, allowed, answer) = if is_own {
            let own = self.search.own.get(&(goal, env))?;
            (own.found, own.allowed, None)
        } else {
            let table = self.table();
            let id = table.find(self.items.notes(), goal, env)?;
            let made = table.get(id).made()?;
            if made.is_late {
                self.items.use_late(Read::answer(Known::index(self.rules, self.mode), id));
            }
            (made.found, made.allowed, Some(id))
        };
        // One that was too deep serves for everybody who may go no deeper, any other if it lies no deeper than allowed.
        let serves = if found.verdict == Verdict::TooDeep {
            left <= allowed
        } else {
            found.height <= left
        };
        if !serves {
            // To find it out again takes twice as long at each level.
            self.note_costly();
            return None;
        }
        self.counts.hits += 1;
        self.search.height = self.search.height.max(found.height + 1);
        match answer {
            Some(id) => self.note_answer(id),
            None => self.items.note_some(self.search.own[&(goal, env)].read),
        }
        Some(found)
    }

    fn work_out(&mut self, key: Asked, is_own: bool, depth: u16, left: u16) -> Found {
        let (goal, env) = key;
        self.counts.worked += 1;
        let trials = self.counts.trials;
        let at = self.search.stack.len();
        self.search.stack.push(key);
        let mark = self.mark();
        let aside = self.put_aside();

        let with_lifetimes = self.begin_with_placeholders(goal);
        let under = self.for_lifetimes.placeholders;
        let p = Pending { goal: with_lifetimes, env, depth, is_raw: false, above: None, floor: None, under };
        let (worked_out, by, value) = self.work(with_lifetimes, &p);
        let finished = value.and_then(|value| self.finished_value(value));
        let is_open = value.is_some() && finished.is_none();
        let verdict = if is_open && worked_out == Verdict::Yes {
            Verdict::Maybe
        } else {
            worked_out
        };

        self.undo(mark.without_relations());
        self.search.stack.pop();
        let (lowest, mut height) = (self.search.lowest, self.search.height);
        let reads = self.take_back(aside, worked_out);
        if self.mode != Mode::Overlap && is_own {
            self.items.note(Read::own());
        }
        // What it rests on is known to this body only, or not known yet.
        let is_own = is_own || self.items.is_own_since(reads);
        // How deep it may go hangs on who asks first. Only answers are kept for others that do not.
        let is_own = is_own || verdict == Verdict::TooDeep;
        let rests_on_open = lowest.is_below(at) && verdict != Verdict::No;
        self.search.lowest.include(lowest);
        self.search.height = self.search.height.max(if rests_on_open { height } else { height + 1 });
        // All members of a cycle have one height, the highest they lead to outside of it and their number: so it does
        // not matter where one came in.
        if lowest == Lowest(Some(at)) {
            let members = self.search.provisional.values().filter(|x| !x.lowest.is_below(at)).count();
            let members = u16::try_from(members).unwrap_or(u16::MAX);
            height = height.saturating_add(members);
            if members > 0 {
                self.search.height = self.search.height.max(height.saturating_add(1));
            }
        }
        let found = Found { verdict, by, value: finished, height };
        self.trace(|a| {
            let value = found.value.map_or(String::new(), |v| a.show(v));
            format!("{}= {verdict:?} {by:?} {} {value}", " ".repeat(at), a.show(goal))
        });

        // An answer that rests on a question still open is good only while that is open; a no would be one in any case.
        if rests_on_open {
            for other in self.search.provisional.values_mut().filter(|x| !x.lowest.is_below(at)) {
                other.lowest = lowest;
                other.is_plain &= verdict == Verdict::Yes;
            }
            let is_plain = self.counts.trials == trials;
            let mut read = self.items.group_since(reads);
            if self.items.trial.has(Mistake::CycleForgets) {
                self.items.take_since(reads, &[]);
                read = None;
            }
            self.search
                .provisional
                .insert(key, Provisional { found, lowest, is_plain, read });
            return found;
        }
        let members = self.end_cycle(at);
        if is_own || !self.settings.use_known {
            let read = self.items.group_since(reads);
            if !self.settings.use_known {
                return found;
            }
            let is_better = |old: &OwnAnswer| old.found.verdict == Verdict::TooDeep && left > old.allowed;
            if self.search.own.get(&key).is_none_or(is_better) {
                self.search.own.insert(key, OwnAnswer { found, allowed: left, read });
            }
            return found;
        }
        let reads = if self.items.is_on() {
            self.items.take_since(reads, &implied_by(&self.terms, goal))
        } else {
            Box::default()
        };
        let answer = Answer::new(goal, env, found, left, reads);
        let is_late = answer.is_late(false);
        let id = self.table().put(self.items.notes(), answer);
        self.note_answer(id);
        self.hand_up(is_late);
        // If the cycle holds, so does everybody on it, for each needs all the others.
        if found.verdict != Verdict::Yes {
            return found;
        }
        let of_member: &[Read] = if self.items.is_on() {
            &[Read::answer(Known::index(self.rules, self.mode), id)]
        } else {
            &[]
        };
        for ((goal, env), member) in members {
            if member.is_plain && member.found.verdict == Verdict::Yes && !self.is_about_own(goal) {
                let found = Found { height: found.height, ..member.found };
                let answer = Answer::new(goal, env, found, left, of_member.into());
                self.table().put(self.items.notes(), answer);
            }
        }
        found
    }
    /// The cycle that begins at this place ends. Those that were on it.
    fn end_cycle(&mut self, at: usize) -> Vec<(Asked, Provisional)> {
        if self.search.provisional.is_empty() {
            return vec![];
        }
        self.search.provisional.extract_if(|_, x| !x.lowest.is_below(at)).collect()
    }

    fn put_aside(&mut self) -> Aside {
        Aside {
            lowest: std::mem::take(&mut self.search.lowest),
            height: std::mem::take(&mut self.search.height),
            reads: self.items.begin(),
            relations: std::mem::take(&mut self.for_lifetimes.relations),
            lifetimes: std::mem::replace(&mut self.lifetimes, Lifetimes::Erased),
            placeholders: std::mem::take(&mut self.for_lifetimes.placeholders),
            first: std::mem::take(&mut self.first),
            verdict_only: std::mem::replace(&mut self.verdict_only, true),
            ran_deep: std::mem::take(&mut self.ran_deep),
        }
    }
    /// Says how much had been read before the goal.
    fn take_back(&mut self, aside: Aside, verdict: Verdict) -> usize {
        self.search.lowest = aside.lowest;
        self.search.height = aside.height;
        self.for_lifetimes.relations = aside.relations;
        self.for_lifetimes.placeholders = aside.placeholders;
        self.lifetimes = aside.lifetimes;
        self.first = aside.first;
        self.verdict_only = aside.verdict_only;
        self.ran_deep |= aside.ran_deep || verdict == Verdict::TooDeep;
        aside.reads
    }
    /// The placeholders of a goal count as made before all else, and each lifetime that was left out gets a variable
    /// that can name none of them.
    fn begin_with_placeholders(&mut self, goal: Term) -> Term {
        let mut placeholders = 0;
        if self.terms.has(goal, Flags::PLACEHOLDER) {
            self.terms.visit(goal, &mut |t| {
                if let Kind::Placeholder(i) = self.terms.kind(t) {
                    placeholders = placeholders.max(i + 1);
                }
                true
            });
        }
        if placeholders > 0 || matches!(self.terms.kind(goal), Kind::ForAll(_)) {
            self.begin_to_relate();
        }
        self.for_lifetimes.placeholders = placeholders;
        if placeholders > 0 {
            self.with_lifetime_variables_at(goal, 0)
        } else {
            goal
        }
    }
    /// The value of an associated type as others may use it; `None`: something in it is still open.
    fn finished_value(&mut self, value: Term) -> Option<Term> {
        let value = self.resolve(value);
        let value = self.zonk(value);
        if self.terms.has(value, Flags::VAR) {
            None
        } else if self.terms.has(value, Flags::LIFETIME_VAR) {
            Some(self.terms.erase(value))
        } else {
            Some(value)
        }
    }

    /// Works on a goal of one of the kinds that `Question` allows: the verdict, what it holds by, and the value of an
    /// associated type.
    pub(crate) fn work(&mut self, goal: Term, p: &Pending) -> (Verdict, Option<Source>, Option<Term>) {
        match self.terms.kind(goal) {
            Kind::Trait(_) | Kind::NotTrait(_) => {
                let (candidate, saved) = match self.select(goal, p) {
                    Selected::One(candidate, saved) => (candidate, saved),
                    Selected::Ambiguous => return (Verdict::Maybe, None, None),
                    Selected::None => return (Verdict::No, None, None),
                    Selected::TooDeep => return (Verdict::TooDeep, None, None),
                };
                let verdict = if let Some(saved) = saved {
                    match self.redo(*saved) {
                        (Verdict::Maybe, rest) => self.work_on(rest).0,
                        (verdict, _) => verdict,
                    }
                } else {
                    let mut goals = vec![];
                    if self.confirm(&candidate, goal, p, &mut goals) {
                        self.work_on(goals).0
                    } else {
                        Verdict::No
                    }
                };
                (verdict, Some(candidate.source), None)
            }
            Kind::Assoc(_) => match self.project(goal, p) {
                Projected::Is(value, mut goals) => {
                    let value = self.normalize(value, &self.for_value(value, p), &mut goals);
                    (self.work_on(goals).0, None, Some(value))
                }
                Projected::Rigid => (Verdict::Yes, None, Some(goal)),
                Projected::Ambiguous => (Verdict::Maybe, None, None),
                Projected::No => (Verdict::No, None, None),
                Projected::TooDeep => (Verdict::TooDeep, None, None),
            },
            Kind::WellFormed => {
                let mut goals = vec![];
                self.well_formed(self.terms.child(goal, 0), p, &mut goals);
                (self.work_on(goals).0, None, None)
            }
            Kind::ForAll(_) => {
                self.in_for = true;
                self.wants_first = true;
                let verdict = self.work_on_one(p.with(goal)).0;
                self.in_for = false;
                let by = match std::mem::take(&mut self.first) {
                    Choice::Is(source) => Some(source),
                    Choice::Undecided | Choice::Nothing => None,
                };
                (verdict, by, None)
            }
            kind => unreachable!("`Question` does not allow {kind:?}"),
        }
    }
}

fn swap_placeholders(terms: &mut Terms, term: Term, from: &[Term], to: &[Term]) -> Term {
    terms.map(term, &mut |terms, t, _| {
        if !terms.has(t, Flags::PLACEHOLDER) {
            return Some(t);
        }
        from.iter().position(|&f| f == t).map(|i| to[i])
    })
}

/// What the answer to a goal has read in any case.
pub(crate) fn implied_by(terms: &Terms, goal: Term) -> [Option<Read>; 4] {
    match terms.kind(goal) {
        Kind::Trait(id) | Kind::NotTrait(id) => [
            Some(Read::of(ReadKind::Trait, id.0)),
            Some(Read::of(ReadKind::Blanket, id.0)),
            Some(Read::of(ReadKind::Special, id.0)),
            Head::of(terms, terms.child(goal, 0)).map(|head| Read::bucket(id, head)),
        ],
        Kind::Assoc(id) => [Some(Read::of(ReadKind::Assoc, id.0)), None, None, None],
        _ => [None; 4],
    }
}
