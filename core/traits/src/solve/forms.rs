//! Goals with variables that are asked as a whole. What comes of one depends on its form alone, so it is remembered for
//! others of the same form in the body.
use super::{empty, steps::Step, Asker, Lowest, Outcome, Pending};
use crate::{ids::*, items::*, known::*, reads::Read, term::*, trial::Mistake};
use rustc_hash::FxHashMap;
use std::ops::Range;

/// A goal with slots for its variables, numbered by first use, under these bounds.
type Form = (Term, EnvId);

pub(super) struct Forms {
    remembered: FxHashMap<Form, Memo>,
    /// What variables became, for all of `remembered`.
    learned: Vec<Term>,
    /// Those that are being worked on.
    stack: Vec<Form>,
    /// Since the last of them began.
    lowest: Lowest,
    /// Terms without variables, and what they are with their associated types replaced, if no goal came up with that.
    normal: FxHashMap<Form, Term>,
}

/// What came of a goal of some form.
#[derive(Clone)]
struct Memo {
    outcome: Outcome,
    /// Where in `learned` stands what its variables became. Nowhere if they stayed as they were.
    learned: Range<usize>,
    /// What was read for it.
    read: Option<Read>,
}

impl Default for Forms {
    fn default() -> Self {
        Forms {
            remembered: FxHashMap::default(),
            learned: vec![],
            stack: vec![],
            lowest: Lowest::default(),
            normal: FxHashMap::default(),
        }
    }
}

impl Forms {
    pub fn clear(&mut self) {
        empty(&mut self.remembered);
        empty(&mut self.normal);
        self.learned.clear();
    }
}

impl<I: Items> Asker<'_, I> {
    pub(super) fn ask_by_form(&mut self, goal: Term, p: Pending) -> Step {
        // It names no lifetime, so no `for` around it matters.
        let p = Pending { under: 0, ..p };
        let is_first = std::mem::take(&mut self.wants_first);
        let mut variables: Vec<Term> = vec![];
        let form = (self.with_slots(goal, &mut variables), p.env);
        if let Some(Outcome { verdict, choice }) = self.recall(form, &mut variables) {
            if is_first {
                self.first = choice;
            }
            return Step::of(verdict, goal, p);
        }
        if let Some(i) = self.forms.stack.iter().rposition(|x| *x == form) {
            self.forms.lowest.include(Lowest(Some(i)));
            let holds = self.forms.stack[i..].iter().all(|&(goal, _)| self.is_coinductive(goal));
            return if holds { Step::Done } else { Step::Wait(p.waiting(goal)) };
        }
        let at = self.forms.stack.len();
        self.forms.stack.push(form);
        let lowest_before = std::mem::take(&mut self.forms.lowest);
        let first = std::mem::take(&mut self.first);
        let mark = self.mark();
        let own = variables.len();
        let read_before = self.items.begin();

        self.wants_first = true;
        let verdict = match self.step_resolved(goal, p.clone()) {
            Step::Done => Verdict::Yes,
            Step::No => Verdict::No,
            Step::TooDeep => Verdict::TooDeep,
            Step::Wait(_) => Verdict::Maybe,
            Step::More(goals) => self.work_on(goals).0,
        };

        let choice = std::mem::replace(&mut self.first, first);
        if is_first {
            self.first = choice;
        }
        self.forms.stack.pop();
        let lowest = self.forms.lowest;
        self.forms.lowest.include(lowest_before);
        if verdict == Verdict::No {
            self.undo(mark);
        }
        // What rests on a goal still open is good only while that is open.
        if !lowest.is_below(at) && verdict != Verdict::TooDeep {
            self.remember(form, &mut variables, own, Outcome { verdict, choice }, read_before);
        }
        Step::of(verdict, goal, p)
    }

    /// What came of a goal of this form before; its bindings are made again.
    fn recall(&mut self, form: Form, variables: &mut Vec<Term>) -> Option<Outcome> {
        let Memo { outcome, learned, read } = self.forms.remembered.get(&form)?.clone();
        if !self.items.trial.has(Mistake::MemoryForgets) {
            self.items.note_some(read);
        }
        self.counts.remembered += 1;
        for (i, at) in learned.enumerate() {
            let became = self.forms.learned[at];
            if self.terms.kind(became) == Kind::Slot(self.var_kind(variables[i]), i as u32) {
                continue;
            }
            let became = self.fill_slots(became, variables);
            if !self.unify(variables[i], became) {
                return Some(Outcome { verdict: Verdict::No, ..outcome });
            }
        }
        Some(outcome)
    }
    /// `own`: how many variables the goal had. `read_before`: how much had been read before it was asked.
    fn remember(&mut self, form: Form, variables: &mut Vec<Term>, own: usize, outcome: Outcome, read_before: usize) {
        let from = self.forms.learned.len();
        let learned_nothing = variables[..own].iter().all(|&t| self.shallow(t) == t);
        if outcome.verdict != Verdict::No && !learned_nothing {
            for i in 0..own {
                let became = self.resolve(variables[i]);
                // The next one to ask knows nothing of the lifetimes of this try.
                let became = self.without_trial(became);
                let became = self.with_slots(became, variables);
                self.forms.learned.push(became);
            }
        }
        let learned = from..self.forms.learned.len();
        let read = if self.items.is_on() {
            self.items.group_since(read_before)
        } else {
            None
        };
        self.forms.remembered.insert(form, Memo { outcome, learned, read });
    }
    pub(crate) fn forget_forms(&mut self) {
        self.forms.clear();
    }

    /// Whether what a term without variables comes to may be remembered for the body, and taken from there. Not within
    /// a search, whose answer must have read all that it rests on itself, nor while nothing is noted; and not deeper
    /// down, where what is known may be too deep.
    pub(super) fn may_remember_normal(&self, term: Term, depth: u16) -> bool {
        let is_plain = !term.is_local() && !self.terms.has(term, Flags::PLACEHOLDER.or(Flags::OPAQUE));
        let is_outermost =
            depth == 0 && self.search.depth() == 0 && !self.items.is_quiet() && !self.relates_lifetimes();
        is_plain && is_outermost && self.settings.use_known && self.own.is_empty() && self.mode != Mode::Overlap
    }
    pub(super) fn known_normal(&self, term: Term, env: EnvId) -> Option<Term> {
        self.forms.normal.get(&(term, env)).copied()
    }
    pub(super) fn remember_normal(&mut self, term: Term, env: EnvId, is: Term) {
        if !is.is_local() {
            self.forms.normal.insert((term, env), is);
        }
    }

    /// The term with any lifetime in the place of those that a `for` had while it was tried.
    pub fn without_trial(&mut self, term: Term) -> Term {
        const OF_TRIAL: Flags = Flags::LIFETIME_VAR.or(Flags::PLACEHOLDER);
        if !self.terms.has(term, OF_TRIAL) {
            return term;
        }
        let erased = self.terms.global.erased();
        self.terms.map(term, &mut |terms, part, _| {
            if !terms.has(part, OF_TRIAL) {
                return Some(part);
            }
            matches!(terms.kind(part), Kind::LifetimeVar(_) | Kind::Placeholder(_)).then_some(erased)
        })
    }
    fn var_kind(&self, variable: Term) -> VarKind {
        kind_of_var(self.terms.kind(variable)).expect("a variable")
    }
    /// With a slot for each variable. Those that are not among `variables` yet are added.
    pub(super) fn with_slots(&mut self, term: Term, variables: &mut Vec<Term>) -> Term {
        if !self.terms.has(term, Flags::VAR) {
            return term;
        }
        // What becomes twice as large at each level is too large long before it is too deep.
        const MOST: usize = 1 << 10;
        let slots = &mut self.variables;
        let new = self.terms.map(term, &mut |terms, t, _| {
            if !terms.has(t, Flags::VAR) || variables.len() > MOST {
                return Some(t);
            }
            let kind = kind_of_var(terms.kind(t))?;
            let i = variables.iter().position(|&v| v == t).unwrap_or_else(|| {
                variables.push(t);
                variables.len() - 1
            });
            Some(slots.slot(terms, kind, i as u32))
        });
        if variables.len() > MOST {
            self.left_after_deep = Some(0);
        }
        new
    }
    /// With the variables in their slots; new ones where there are too few.
    fn fill_slots(&mut self, term: Term, variables: &mut Vec<Term>) -> Term {
        if !self.terms.has(term, Flags::SLOT) {
            return term;
        }
        let mut needed = vec![];
        self.terms.visit(term, &mut |t| {
            if let Kind::Slot(kind, i) = self.terms.kind(t) {
                needed.push((i as usize, kind));
            }
            self.terms.has(t, Flags::SLOT)
        });
        needed.sort();
        for (i, kind) in needed {
            while variables.len() <= i {
                variables.push(self.variable(kind));
            }
        }
        self.terms.map(term, &mut |terms, t, _| {
            if !terms.has(t, Flags::SLOT) {
                return Some(t);
            }
            match terms.kind(t) {
                Kind::Slot(_, i) => Some(variables[i as usize]),
                _ => None,
            }
        })
    }
}

fn kind_of_var(kind: Kind) -> Option<VarKind> {
    match kind {
        Kind::TypeVar(_) => Some(VarKind::Type),
        Kind::IntVar(_) => Some(VarKind::Integer),
        Kind::FloatVar(_) => Some(VarKind::Float),
        Kind::ConstVar(_) => Some(VarKind::Const),
        _ => None,
    }
}
