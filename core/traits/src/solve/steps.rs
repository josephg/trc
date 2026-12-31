//! Going on with goals, one step after the other.
use super::{
    assoc::Projected, select::Selected, Above, Asker, Choice, Gap, Outcome, Pending, Relation, RelationKind, NESTING,
};
use crate::{ids::*, items::*, known::*, term::*};
use std::rc::Rc;

/// What came of looking at a goal once.
pub(super) enum Step {
    Done,
    No,
    TooDeep,
    /// It must wait, in this form.
    Wait(Pending),
    /// It holds if these do.
    More(Vec<Pending>),
}

impl Step {
    pub fn of(verdict: Verdict, goal: Term, p: Pending) -> Step {
        match verdict {
            Verdict::Yes => Step::Done,
            Verdict::No => Step::No,
            Verdict::TooDeep => Step::TooDeep,
            Verdict::Maybe => Step::Wait(p.waiting(goal)),
        }
    }
    /// With goals that came up on the way.
    fn and(self, mut others: Vec<Pending>) -> Step {
        match self {
            Step::Done if others.is_empty() => Step::Done,
            Step::Done => Step::More(others),
            Step::Wait(goal) if others.is_empty() => Step::Wait(goal),
            Step::Wait(goal) => {
                others.push(goal);
                Step::More(others)
            }
            Step::More(goals) => {
                others.extend(goals);
                Step::More(others)
            }
            Step::No | Step::TooDeep => self,
        }
    }
}

/// What in a goal ties it to a `for<..>` around it.
const OF_FOR: Flags = Flags::PLACEHOLDER.or(Flags::LIFETIME_VAR);

impl<I: Items> Asker<'_, I> {
    /// Works on a goal of the body: the verdict, and what it was chosen by. Bindings stay. `choice` is what was chosen
    /// before, if the goal was tried already.
    pub(crate) fn try_goal(&mut self, p: Pending, choice: Choice) -> Outcome {
        self.attempt(choice, |a| a.work_on_one(p).0)
    }
    /// Works on goals until nothing moves: the verdict on all of them, and what the first was chosen by. Bindings stay.
    pub fn try_all(&mut self, goals: Vec<Pending>) -> Outcome {
        self.attempt(Choice::Undecided, |a| a.work_on(goals).0)
    }
    fn attempt(&mut self, choice: Choice, work: impl FnOnce(&mut Self) -> Verdict) -> Outcome {
        self.first = choice;
        self.wants_first = choice == Choice::Undecided;
        let verdict = self.for_the_verdict(work);
        self.wants_first = false;
        Outcome { verdict, choice: self.first }
    }
    /// The goals that an open goal comes to, if an impl was `chosen` for it and nothing else can prove it: what that
    /// demands, and the impls that alone can prove this, and so on. In rustc they are goals of the body by themselves.
    /// Those that name types which only the impl knows are left out.
    pub(crate) fn demands_behind(&mut self, goal: Term, env: EnvId, chosen: Choice) -> Vec<Term> {
        let known = self.variables() as u32;
        let mut found = self.trying(|a| {
            let mut found = vec![];
            a.look_behind(Pending::new(goal, env), chosen, &mut found);
            found
        });
        let mut named = vec![];
        found.retain(|&goal| {
            named.clear();
            self.unbound(goal, &mut named);
            named.iter().all(|variable| *variable < known)
        });
        found
    }
    fn look_behind(&mut self, p: Pending, chosen: Choice, found: &mut Vec<Term>) {
        /// As many levels as an impl for a type within others can sensibly need.
        const DEEPEST: u16 = 16;
        let Choice::Is(Source::Impl(id)) = chosen else {
            let goal = self.resolve(p.goal);
            found.push(goal);
            return;
        };
        let mut demands = vec![];
        if p.depth == DEEPEST || self.confirm_impl(id, p.goal, &p, &mut demands).is_none() {
            return;
        }
        for demand in demands {
            let outcome = self.try_goal(demand.clone(), Choice::Undecided);
            if outcome.verdict == Verdict::Maybe {
                self.look_behind(demand, outcome.choice, found)
            }
        }
    }
    /// The verdict on one goal; nothing of it stays.
    pub fn probe(&mut self, p: Pending) -> Verdict {
        self.for_the_verdict(|a| a.trying(|a| a.work_on_one(p).0))
    }
    /// What a try that moved something and waits still costs in depth. Nesting may go four times as deep as in rustc,
    /// moves only as often: each makes the types larger.
    pub(crate) fn cost_of_move(&self) -> u16 {
        (self.settings.limit / self.items.recursion_limit()).max(1)
    }

    /// Like `work_on` for one goal, which most are.
    pub(super) fn work_on_one(&mut self, p: Pending) -> (Verdict, Vec<Pending>) {
        let bound = self.bound().len();
        match self.step(p) {
            Step::Done => (Verdict::Yes, vec![]),
            Step::No => (Verdict::No, vec![]),
            Step::TooDeep => (Verdict::TooDeep, vec![]),
            Step::More(goals) => self.work_on(goals),
            Step::Wait(mut p) => {
                if self.bound().len() == bound || self.resolve(p.goal) == p.goal {
                    return (Verdict::Maybe, vec![p]);
                }
                p.depth = p.depth.saturating_add(self.cost_of_move());
                self.work_on(vec![p])
            }
        }
    }
    /// Works on goals until nothing moves: the verdict on all of them, and those that wait. Bindings stay.
    pub(super) fn work_on(&mut self, mut todo: Vec<Pending>) -> (Verdict, Vec<Pending>) {
        let mut ran_deep = false;
        loop {
            let before = self.bound().len();
            let mut rest: Vec<Pending> = vec![];
            todo.reverse();
            while let Some(p) = todo.pop() {
                let bound = self.bound().len();
                match self.step(p) {
                    Step::Done => {}
                    Step::No => return (Verdict::No, vec![]),
                    // A no may still beat it.
                    Step::TooDeep => ran_deep = true,
                    Step::More(goals) => todo.extend(goals.into_iter().rev()),
                    Step::Wait(mut p) => {
                        // It moved something and waits still: that costs a level. `?e == M<<?e as Tr>::A>` moves at
                        // every try, for ever, and never gets deeper by itself.
                        if self.bound().len() > bound && self.resolve(p.goal) != p.goal {
                            p.depth = p.depth.saturating_add(self.cost_of_move());
                        }
                        rest.push(p);
                    }
                }
            }
            // Again if a goal that waits has changed since: a variable that only this pass knew may have been what it
            // waited for.
            let has_moved = self.bound().len() != before && rest.iter().any(|p| self.resolve(p.goal) != p.goal);
            if !has_moved {
                let verdict = match (ran_deep, rest.is_empty()) {
                    (true, _) => Verdict::TooDeep,
                    (false, true) => Verdict::Yes,
                    (false, false) => Verdict::Maybe,
                };
                return (verdict, rest);
            }
            todo = rest;
        }
    }

    fn step(&mut self, p: Pending) -> Step {
        if self.nesting >= NESTING {
            self.note_deep();
            self.trace(|a| format!("nested too deep: {}", a.show(p.goal)));
            self.gap(Gap::NestedTooDeep);
            return Step::TooDeep;
        }
        self.nesting += 1;
        // After one branch that ran too deep, what else its parents ask may go a quarter of what is left, or doubling
        // types take 2^128 steps.
        let limit = self.settings.limit;
        let ran_deep = std::mem::take(&mut self.ran_deep);
        if ran_deep {
            const MOST_LEFT: u16 = 128;
            self.settings.limit = p.depth.min(limit) + limit.saturating_sub(p.depth).min(MOST_LEFT) / 4;
        }
        let lifetimes = self.lifetimes;
        let step = self.step_in(p);
        self.lifetimes = lifetimes;
        self.settings.limit = limit;
        self.ran_deep |= ran_deep || matches!(step, Step::TooDeep);
        self.nesting -= 1;
        step
    }
    /// For rustc the first branch that runs too deep is the end. Here a no may still beat it, but that is not looked
    /// for without end.
    pub(super) fn is_past_deep(&self) -> bool {
        self.left_after_deep == Some(0)
    }
    /// It is as deep as anything may go.
    pub(super) fn note_deep(&mut self) {
        const STEPS_AFTER_DEEP: u32 = 300;
        self.left_after_deep.get_or_insert(STEPS_AFTER_DEEP);
    }
    /// Was something left as it is because it lies too deep?
    pub fn went_too_deep(&self) -> bool {
        self.left_after_deep.is_some()
    }
    /// It may still come to an end, or take twice as long at each level: what an associated type is hangs on that type
    /// itself, or something known is worked out anew as it lies too deep.
    pub(super) fn note_costly(&mut self) {
        const STEPS_LEFT: u32 = 20_000;
        self.left_after_deep.get_or_insert(STEPS_LEFT);
    }
    pub(super) fn count_step(&mut self) {
        self.counts.steps += 1;
        if let Some(left) = &mut self.left_after_deep {
            *left = left.saturating_sub(1)
        }
    }
    fn step_in(&mut self, mut p: Pending) -> Step {
        let is_first = std::mem::take(&mut self.wants_first);
        if self.nesting == 1 && self.search.depth() == 0 && p.depth == 0 {
            self.left_after_deep = None;
        }
        self.count_step();
        if self.is_past_deep() {
            return Step::TooDeep;
        }
        if self.counts.steps > self.settings.fuel {
            self.gap(Gap::OutOfFuel);
            return Step::TooDeep;
        }
        let mut goal = self.resolve(p.goal);
        if p.depth <= self.settings.limit && self.waits_for(goal).is_some() {
            p.floor = p.floor.filter(|_| self.terms.kind(goal) == Kind::Equal);
            return Step::Wait(p.waiting(goal));
        }
        if let Some(Outcome { verdict, choice }) = self.known_at(goal, p.env, p.depth) {
            if is_first {
                self.first = choice.or(self.first);
            }
            return Step::of(verdict, goal, p);
        }

        let mut is_direct = false;
        match self.terms.kind(goal) {
            Kind::ForAll(lifetimes) => {
                if self.is_replaying() {
                    let own = self.new_placeholders(lifetimes.into());
                    goal = self.terms.open(self.terms.child(goal, 0), &own);
                } else if !goal.is_local() && !std::mem::take(&mut self.in_for) {
                    let found = self.answer(goal, p.env, p.depth);
                    if is_first {
                        self.first = found.by.into();
                    }
                    return match found.verdict {
                        Verdict::Maybe => Step::Wait(Pending { goal, ..p }),
                        verdict => Step::of(verdict, goal, p),
                    };
                } else {
                    is_direct = true;
                    goal = self.enter_for(goal, lifetimes, &mut p);
                }
            }
            Kind::Trait(_) | Kind::NotTrait(_) => p.floor = None,
            _ => {}
        }
        let mut out = vec![];
        if p.is_raw {
            goal = self.normalize_goal(goal, &p, &mut out);
            goal = self.resolve(goal);
        }
        if p.depth > self.settings.limit {
            self.note_deep();
            return Step::TooDeep;
        }
        self.trace(|a| format!("{}{} {}", " ".repeat(a.search.depth()), p.depth, a.show(goal)));
        self.wants_first = is_first;
        self.is_direct = is_direct;

        let may_be_remembered = self.verdict_only && !self.relates_lifetimes() && goal.is_local();
        if may_be_remembered
            && matches!(self.terms.kind(goal), Kind::Trait(_))
            && self.terms.has(goal, Flags::LIFETIME_VAR)
            && !self.terms.has(goal, Flags::PLACEHOLDER)
        {
            goal = self.zonk(goal);
        }
        let step =
            if may_be_remembered && goal.is_local() && !self.terms.has(goal, OF_FOR) && self.is_worth_remembering(goal)
            {
                self.ask_by_form(goal, p)
            } else {
                self.step_resolved(goal, p)
            };
        step.and(out)
    }
    /// The inside of a `for<..>`: its lifetimes become placeholders, and lifetimes that were left out get variables.
    fn enter_for(&mut self, goal: Term, lifetimes: u16, p: &mut Pending) -> Term {
        self.begin_to_relate();
        let inside = self.terms.child(goal, 0);
        let inside = self.with_lifetime_variables_at(inside, p.under);
        p.floor = Some(self.for_lifetimes.placeholders);
        let own = self.new_placeholders(lifetimes.into());
        p.under = self.for_lifetimes.placeholders;
        self.terms.open(inside, &own)
    }
    /// Whether something can be said about a goal with variables, so that it pays to look for it among those of its
    /// form.
    fn is_worth_remembering(&self, goal: Term) -> bool {
        match self.terms.kind(goal) {
            Kind::Trait(_) => !self.is_type_var(self.terms.child(goal, 0)),
            Kind::Equal => {
                let assoc_type = self.terms.child(goal, 0);
                self.terms.has(assoc_type, Flags::VAR) && matches!(self.terms.kind(assoc_type), Kind::Assoc(_))
            }
            _ => false,
        }
    }

    /// A goal that is resolved and has its associated types replaced.
    pub(super) fn step_resolved(&mut self, goal: Term, p: Pending) -> Step {
        let is_first = std::mem::take(&mut self.wants_first);
        let is_direct = std::mem::take(&mut self.is_direct);
        match self.terms.kind(goal) {
            Kind::Trait(_) | Kind::NotTrait(_) => self.step_trait(goal, p, is_first, is_direct),
            Kind::Equal => self.step_equal(goal, p),
            Kind::WellFormed => self.step_well_formed(goal, p),
            Kind::Outlives => {
                if self.relates_lifetimes() {
                    let relation = Relation::outlives(self.terms.child(goal, 0), self.terms.child(goal, 1));
                    self.for_lifetimes.relations.push(relation);
                }
                Step::Done
            }
            Kind::TypeOutlives => {
                if self.rules == Rules::New && self.terms.has(goal, Flags::VAR) {
                    return Step::Wait(p.waiting(goal));
                }
                if self.is_replaying() || self.relates_lifetimes() && self.terms.has(goal, Flags::PLACEHOLDER) {
                    let (longer, shorter) = (self.terms.child(goal, 0), self.terms.child(goal, 1));
                    let mut parts = vec![];
                    self.add_parts_that_outlive(longer, &mut parts);
                    let relations = parts.into_iter().map(|part| Relation::outlives(part, shorter));
                    self.for_lifetimes.relations.extend(relations);
                }
                Step::Done
            }
            Kind::ConstHasType => {
                let constant = self.shallow(self.terms.child(goal, 0));
                match self.terms.kind(constant) {
                    Kind::ConstVar(_) => Step::Wait(p.waiting(goal)),
                    // Its declaration says so.
                    Kind::Param(_) => {
                        let wanted = self.shallow(self.terms.child(goal, 1));
                        let said = self.items.envs().get(p.env).clauses().iter().find_map(|clause| {
                            let clause = clause.erased;
                            let is_it = self.terms.kind(clause) == Kind::ConstHasType
                                && self.terms.child(clause, 0) == constant;
                            is_it.then(|| self.terms.child(clause, 1))
                        });
                        let is_other = said.is_some_and(|said| said != wanted && !self.is_type_var(wanted));
                        if is_other {
                            Step::No
                        } else {
                            Step::Done
                        }
                    }
                    _ => Step::Done,
                }
            }
            Kind::DynCompatible(id) => {
                if self.items.allows_objects(id) {
                    Step::Done
                } else {
                    Step::No
                }
            }
            Kind::Subtype | Kind::Coerce => self.step_subtype(goal, p),
            Kind::Ambiguous => Step::Wait(p.waiting(goal)),
            _ => {
                self.gap(Gap::PredicateNotCovered);
                Step::Done
            }
        }
    }

    fn step_trait(&mut self, goal: Term, p: Pending, is_first: bool, is_direct: bool) -> Step {
        if self.is_replaying() && self.apply_rules_of(goal, p.env) {
            return Step::Done;
        }
        if self.terms.has(goal, OF_FOR) {
            self.begin_to_relate();
        }
        let goal = self.zonk(goal);
        if !goal.is_local() && !is_direct {
            let found = self.answer(goal, p.env, p.depth);
            if is_first {
                self.first = found.by.into();
            }
            return Step::of(found.verdict, goal, p);
        }
        if let Some(verdict) = self.asked_above(goal, &p) {
            return Step::of(verdict, goal, p);
        }
        let from = self.for_lifetimes.relations.len();
        // The goal stands above whatever is asked for its sake, in trials as well; `ask_by_form` has its own stack for
        // that.
        let above = if self.verdict_only || self.is_type_var(self.terms.child(goal, 0)) {
            p.above.clone()
        } else {
            let form = self.with_slots(goal, &mut vec![]);
            Some(Rc::new(Above { goal, form, env: p.env, above: p.above.clone() }))
        };
        let below = Pending { goal, above, ..p.clone() };
        let (candidate, saved) = match self.select(goal, &below) {
            Selected::One(candidate, saved) => (candidate, saved),
            Selected::Ambiguous => return Step::Wait(p.waiting(goal)),
            Selected::TooDeep => return Step::TooDeep,
            Selected::None => {
                if is_first {
                    self.first = Choice::Nothing;
                }
                return Step::No;
            }
        };
        if is_first {
            self.first = Choice::Is(candidate.source);
        }
        if let Some(saved) = saved {
            let (verdict, rest) = self.redo(*saved);
            return if verdict == Verdict::TooDeep {
                Step::TooDeep
            } else {
                Step::More(rest)
            };
        }
        let mut goals = vec![];
        if !self.confirm(&candidate, goal, &below, &mut goals) || self.leaks(from, below.floor) {
            return Step::No;
        }
        if below.floor.is_none() {
            self.count_as_nested(from);
        }
        Step::More(goals)
    }
    /// What was made equal since `from` says nothing against the goal above.
    fn count_as_nested(&mut self, from: usize) {
        for relation in self.for_lifetimes.relations.iter_mut().skip(from) {
            if relation.kind == RelationKind::Equal {
                relation.kind = RelationKind::EqualBelow;
            }
        }
    }

    fn step_equal(&mut self, goal: Term, p: Pending) -> Step {
        let (assoc_type, value) = (self.terms.child(goal, 0), self.terms.child(goal, 1));
        if !matches!(self.terms.kind(assoc_type), Kind::Assoc(_)) {
            return if self.settle(assoc_type, value) {
                Step::Done
            } else if self.is_stuck {
                Step::Wait(p.waiting(goal))
            } else {
                Step::No
            };
        }
        if self.is_replaying() {
            if let Some(is) = self.value_with_lifetimes(assoc_type, p.env) {
                return if self.unify(is, value) { Step::Done } else { Step::No };
            }
        }
        if self.terms.has(assoc_type, OF_FOR) {
            self.begin_to_relate();
        }
        let assoc_type = self.zonk(assoc_type);
        let from = self.for_lifetimes.relations.len();
        let is_old = self.rules == Rules::Old;
        let step =
            if assoc_type.is_local() || is_old && p.floor.is_some() && self.terms.has(assoc_type, Flags::PLACEHOLDER) {
                self.step_value(assoc_type, value, p, from)
            } else {
                self.step_known_value(assoc_type, value, p, from)
            };
        if !is_old {
            self.count_as_nested(from);
        }
        step
    }
    fn wait_for_value(&mut self, assoc_type: Term, value: Term, p: Pending) -> Step {
        let goal = self.terms.make(Kind::Equal, &[assoc_type, value]);
        Step::Wait(p.waiting(goal))
    }
    /// An associated type without variables.
    fn step_known_value(&mut self, assoc_type: Term, value: Term, p: Pending, from: usize) -> Step {
        let found = self.answer(assoc_type, p.env, p.depth);
        match (found.verdict, found.value) {
            (Verdict::Yes, Some(is)) => {
                if self.settle(is, value) {
                    let leaks = self.rules == Rules::Old && self.leaks(from, p.floor);
                    return if leaks { Step::No } else { Step::Done };
                }
                if self.is_stuck {
                    self.wait_for_value(assoc_type, value, p)
                } else {
                    Step::No
                }
            }
            (Verdict::Maybe, Some(is)) => {
                if self.settle(is, value) || self.is_stuck {
                    self.wait_for_value(assoc_type, value, p)
                } else {
                    Step::No
                }
            }
            (Verdict::No, _) => Step::No,
            (Verdict::TooDeep, _) => Step::TooDeep,
            (Verdict::Yes | Verdict::Maybe, None) => self.wait_for_value(assoc_type, value, p),
        }
    }
    fn step_value(&mut self, assoc_type: Term, value: Term, p: Pending, from: usize) -> Step {
        match self.project(assoc_type, &p) {
            Projected::Is(is, mut goals) => {
                let is = self.normalize(is, &p.deeper(), &mut goals);
                if self.settle(is, value) && !(self.rules == Rules::Old && self.leaks(from, p.floor)) {
                    Step::More(goals)
                } else if self.is_stuck {
                    self.wait_for_value(assoc_type, value, p)
                } else {
                    Step::No
                }
            }
            Projected::Rigid => {
                if self.unify(assoc_type, value) {
                    Step::Done
                } else {
                    Step::No
                }
            }
            Projected::Ambiguous => self.wait_for_value(assoc_type, value, p),
            Projected::No => Step::No,
            Projected::TooDeep => Step::TooDeep,
        }
    }

    fn step_well_formed(&mut self, goal: Term, p: Pending) -> Step {
        if goal.is_local() {
            if let Some(is_formed) = self.is_formed_so_far(self.terms.child(goal, 0), p.env) {
                return if is_formed {
                    Step::Done
                } else {
                    Step::Wait(p.waiting(goal))
                };
            }
        }
        let of = self.shallow(self.terms.child(goal, 0));
        if matches!(self.terms.kind(of), Kind::TypeVar(_) | Kind::ConstVar(_)) {
            return Step::Wait(p.waiting(goal));
        }
        if !goal.is_local() && !self.terms.has(goal, Flags::PLACEHOLDER) {
            let found = self.answer(goal, p.env, p.depth);
            return Step::of(found.verdict, goal, p);
        }
        let mut goals = vec![];
        self.well_formed(of, &p, &mut goals);
        Step::More(goals)
    }

    /// What in a type must outlive what the type must outlive: its lifetimes, and its parameters as a whole.
    pub(super) fn add_parts_that_outlive(&self, term: Term, parts: &mut Vec<Term>) {
        const ANY: Flags = Flags::LIFETIME.or(Flags::PLACEHOLDER).or(Flags::PARAM);
        let (node, children) = self.terms.node_and_children(term);
        let counts: &[Term] = match node.kind {
            Kind::Bound(..) => &[],
            Kind::Param(_) if !self.is_replaying() => &[],
            kind if kind.is_lifetime() || matches!(kind, Kind::Param(_)) => {
                if !parts.contains(&term) {
                    parts.push(term);
                }
                &[]
            }
            _ if !node.flags.any_of(ANY) => &[],
            Kind::Assoc(_) | Kind::Opaque(_) if !self.is_replaying() => &[],
            Kind::Assoc(_) | Kind::Opaque(_) if self.keeps_aliases => {
                if !parts.contains(&term) {
                    parts.push(term);
                }
                &[]
            }
            Kind::Closure(_) => &children[children.len() - 1..],
            Kind::AsyncClosure(_) => &children[children.len() - 2..children.len() - 1],
            // What it takes and what it holds, but not what it gives.
            Kind::Coroutine(_) => {
                self.add_parts_that_outlive(children[children.len() - 4], parts);
                &children[children.len() - 1..]
            }
            // The lifetimes that the name of a fn says are not looked at. rustc: `compute_components`.
            Kind::Function(_) => {
                for &child in children.iter().filter(|child| !self.terms.kind(**child).is_lifetime()) {
                    self.add_parts_that_outlive(child, parts)
                }
                &[]
            }
            _ => &children[..],
        };
        for &child in counts {
            self.add_parts_that_outlive(child, parts);
        }
    }

    /// Whether the goal is asked within itself, and what that means: it holds, it never can, or, with other variables,
    /// nothing yet.
    fn asked_above(&mut self, goal: Term, p: &Pending) -> Option<Verdict> {
        let mut next = p.above.clone();
        let mut holds = self.is_coinductive(goal);
        while let Some(above) = next {
            holds &= self.is_coinductive(above.goal);
            if above.env == p.env && self.terms.kind(above.goal) == self.terms.kind(goal) {
                let now = self.resolve(above.goal);
                if self.zonk(now) == goal {
                    return Some(if holds { Verdict::Yes } else { Verdict::TooDeep });
                }
                if above.form == self.with_slots(goal, &mut vec![]) {
                    return Some(if holds { Verdict::Yes } else { Verdict::Maybe });
                }
            }
            next = above.above.clone();
        }
        None
    }
    /// Whether a goal that is asked within itself holds.
    pub(super) fn is_coinductive(&self, goal: Term) -> bool {
        match self.terms.kind(goal) {
            Kind::Trait(id) => self.items.trait_(id).is_some_and(|t| t.is_coinductive),
            Kind::Assoc(_) => true,
            Kind::ForAll(_) => self.is_coinductive(self.terms.child(goal, 0)),
            _ => false,
        }
    }

    /// The unbound variable that a resolved goal is about, if it is about one: nothing can be said before that is
    /// known.
    pub fn waits_for(&self, goal: Term) -> Option<Term> {
        const ANY: Flags = Flags::ASSOC.or(Flags::OPAQUE);
        let (node, children) = self.terms.node_and_children(goal);
        if !node.flags.any_of(Flags::VAR) || self.is_replaying() {
            return None;
        }
        let about = match node.kind {
            Kind::Trait(_) | Kind::NotTrait(_) | Kind::WellFormed if !node.flags.any_of(ANY) => children[0],
            Kind::Equal => {
                let (assoc_kind, assoc_args) = self.terms.kind_and_children(children[0]);
                let is_odd = |&t: &Term| self.terms.has(t, ANY);
                let is_assoc = matches!(assoc_kind, Kind::Assoc(_));
                if !is_assoc || is_odd(&children[1]) || assoc_args.iter().any(is_odd) {
                    return None;
                }
                assoc_args[0]
            }
            _ => return None,
        };
        self.is_type_var(about).then_some(about)
    }
    /// The answer to a goal without variables whose types are written out; `None`: it must be worked on.
    pub fn known(&mut self, goal: Term, env: EnvId) -> Option<Outcome> {
        self.known_at(goal, env, 0)
    }
    pub(crate) fn known_at(&mut self, goal: Term, env: EnvId, depth: u16) -> Option<Outcome> {
        const ODD: Flags = Flags::OPAQUE.or(Flags::PLACEHOLDER);
        if goal.is_local() || self.relates_lifetimes() || self.terms.has(goal, ODD) {
            return None;
        }
        if self.terms.has(goal, Flags::ASSOC) {
            // As `step_in` does it, with nothing around it that would have to be set up for that.
            if !matches!(self.terms.kind(goal), Kind::Trait(_)) {
                return None;
            }
            let goal = self.plainly_normal(goal, env, depth)?;
            let found = self.answer(goal, env, depth);
            return Some(Outcome { verdict: found.verdict, choice: found.by.into() });
        }
        let surely = |choice| Some(Outcome { verdict: Verdict::Yes, choice });
        match self.terms.kind(goal) {
            Kind::Trait(id) => {
                // A parameter is `Sized` by a bound, all others by themselves.
                let is_param = matches!(self.terms.kind(self.terms.child(goal, 0)), Kind::Param(_));
                if Some(id) == self.items.lang().sized && self.holds_plainly(goal, env) && !is_param {
                    return surely(Choice::Is(Source::BuiltIn));
                }
            }
            Kind::NotTrait(_) => {}
            Kind::ForAll(_) if !self.in_for => {}
            Kind::WellFormed if self.holds_plainly(goal, env) => return surely(Choice::Undecided),
            Kind::WellFormed => {
                let verdict = self.answer(goal, env, depth).verdict;
                return Some(Outcome { verdict, choice: Choice::Undecided });
            }
            _ => return None,
        }
        let found = self.answer(goal, env, depth);
        Some(Outcome { verdict: found.verdict, choice: found.by.into() })
    }
}
