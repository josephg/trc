//! Inference variables: what they are bound to, and how bindings are taken back.
use super::{Asker, Pending, Relation};
use crate::{items::*, known::Verdict, term::*, terms::Terms};
use rustc_hash::FxHashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Value {
    /// Unbound. It cannot name placeholders from this number on: they were made later.
    Free(u32),
    Is(Term),
}

/// All kinds of variables share their numbers, which begin at 0 in each body.
pub(super) struct Variables {
    values: Vec<Value>,
    /// What was there before each change.
    trail: Vec<(u32, Value)>,
    /// How many bindings the body ever made, those undone included.
    bindings: u32,
    /// The same when some were last undone.
    undone_at: u32,
    /// Those that were bound, in order.
    bound: Vec<u32>,
    terms: Numbered,
    slots: Numbered,
}

/// The terms of variables or slots, by kind and number. They are found by number and nowhere else, so that they need no
/// hash. There is one for each number and kind, also after a try is undone and numbers are used again.
#[derive(Default)]
struct Numbered([Vec<Option<Term>>; 4]);

impl Numbered {
    fn get(&mut self, terms: &mut Terms, kind: VarKind, i: u32, make: impl FnOnce() -> Kind) -> Term {
        let all = &mut self.0[kind as usize];
        let i = i as usize;
        if all.len() <= i {
            all.resize(i + 1, None);
        }
        *all[i].get_or_insert_with(|| terms.make_unlisted(make()))
    }
    fn clear(&mut self) {
        self.0.iter_mut().for_each(Vec::clear);
    }
}

impl Default for Variables {
    fn default() -> Self {
        Variables {
            values: vec![],
            trail: vec![],
            bindings: 1,
            undone_at: 0,
            bound: vec![],
            terms: Numbered::default(),
            slots: Numbered::default(),
        }
    }
}

impl Variables {
    pub fn clear(&mut self) {
        self.values.clear();
        self.trail.clear();
        self.bindings = 1;
        self.undone_at = 0;
        self.bound.clear();
        self.terms.clear();
        self.slots.clear();
    }
    pub fn slot(&mut self, terms: &mut Terms, kind: VarKind, i: u32) -> Term {
        self.slots.get(terms, kind, i, || Kind::Slot(kind, i))
    }
    pub fn value(&self, i: u32) -> Value {
        self.values[i as usize]
    }
    /// Of an unbound variable: the placeholders below this number it can name.
    pub fn level(&self, i: u32) -> u32 {
        match self.value(i) {
            Value::Free(level) => level,
            Value::Is(_) => unreachable!("a variable is bound once"),
        }
    }
    pub fn set(&mut self, i: u32, value: Value) {
        self.trail.push((i, self.values[i as usize]));
        self.values[i as usize] = value;
        if let Value::Is(_) = value {
            self.bound.push(i);
            self.bindings += 1;
        }
    }

    #[inline]
    fn shallow(&self, terms: &Terms, mut term: Term) -> Term {
        while term.is_local() {
            let Some(i) = terms.kind(term).variable() else { break };
            let Value::Is(to) = self.values[i as usize] else { break };
            term = to;
        }
        term
    }
    /// What a variable stands for is worked out once, if there are many.
    fn put_in(&self, terms: &mut Terms, term: Term, done: &mut (u32, FxHashMap<u32, Term>)) -> Term {
        const FEW: u32 = 32;
        terms.map(term, &mut |terms, t, _| {
            if !terms.has(t, Flags::VAR) {
                return Some(t);
            }
            let mut i = terms.kind(t).variable()?;
            let Value::Is(mut to) = self.values[i as usize] else {
                return Some(t);
            };
            // Variables may stand for one another in a long row, as those of many `else if`.
            while let Some(next) = terms.kind(to).variable() {
                let Value::Is(further) = self.values[next as usize] else { break };
                (i, to) = (next, further);
            }
            if !terms.has(to, Flags::VAR) {
                return Some(to);
            }
            done.0 += 1;
            let is_large = done.0 > FEW;
            if is_large {
                if let Some(&there) = done.1.get(&i) {
                    return Some(there);
                }
            }
            let new = self.put_in(terms, to, done);
            if is_large {
                done.1.insert(i, new);
            }
            Some(new)
        })
    }
}

/// How things stood when a try began.
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    values: usize,
    trail: usize,
    bound: usize,
    lifetime_vars: usize,
    pub(super) relations: usize,
}

impl Mark {
    /// For a try that began without any relations.
    pub fn without_relations(self) -> Self {
        Mark { relations: 0, ..self }
    }
}

/// What a try came to, so that it can be made again without going through it.
pub(super) struct Saved {
    /// What variables that were there before became.
    old: Vec<(u32, Value)>,
    new: Vec<Value>,
    relations: Vec<Relation>,
    lifetime_vars: Vec<u32>,
    pub verdict: Verdict,
    rest: Vec<Pending>,
}

impl<I: Items> Asker<'_, I> {
    pub fn variable(&mut self, kind: VarKind) -> Term {
        self.variable_at(kind, self.for_lifetimes.placeholders)
    }
    /// One that can name the placeholders below `level`.
    pub(super) fn variable_at(&mut self, kind: VarKind, level: u32) -> Term {
        let i = self.variables.values.len() as u32;
        self.variables.values.push(Value::Free(level));
        self.variables.terms.get(&mut self.terms, kind, i, || match kind {
            VarKind::Type => Kind::TypeVar(i),
            VarKind::Integer => Kind::IntVar(i),
            VarKind::Float => Kind::FloatVar(i),
            VarKind::Const => Kind::ConstVar(i),
        })
    }
    /// How many variables there are.
    pub fn variables(&self) -> usize {
        self.variables.values.len()
    }
    /// The variables that were bound, in order. `Open` learns of bindings from it.
    pub(crate) fn bound(&self) -> &[u32] {
        &self.variables.bound
    }
    /// Whether one of the first so many variables was bound after so many bindings.
    pub(crate) fn has_moved(&self, since: usize, variables: usize) -> bool {
        let bound = &self.variables.bound;
        bound[since.min(bound.len())..].iter().any(|&i| (i as usize) < variables)
    }

    /// What a variable is bound to, or the term itself.
    #[inline]
    pub fn shallow(&self, term: Term) -> Term {
        self.variables.shallow(&self.terms, term)
    }
    /// With all bindings put in.
    #[inline]
    pub fn resolve(&mut self, term: Term) -> Term {
        if self.terms.has(term, Flags::VAR) {
            self.put_bindings_in(term)
        } else {
            term
        }
    }
    fn put_bindings_in(&mut self, term: Term) -> Term {
        // Without a new binding a term that had nothing to put in still has nothing, for undoing takes only away. What
        // another one came to be holds until something is undone.
        let now = self.variables.bindings;
        let (at, there) = self.terms.resolved(term);
        if at == now && (there == term || at != self.variables.undone_at) {
            return there;
        }
        let new = self.variables.put_in(&mut self.terms, term, &mut Default::default());
        self.terms.set_resolved(new, now, new);
        if new != term {
            self.terms.set_resolved(term, now, new);
        }
        new
    }
    /// Adds the unbound variables of a resolved term.
    pub fn unbound(&self, term: Term, all: &mut Vec<u32>) {
        self.terms.visit(term, &mut |t| {
            if let Some(i) = self.terms.kind(t).variable() {
                if !all.contains(&i) {
                    all.push(i);
                }
            }
            self.terms.has(t, Flags::VAR)
        });
    }
    /// Binds an unbound variable to a term that does not name it.
    pub(crate) fn plug(&mut self, variable: u32, term: Term) {
        self.variables.set(variable, Value::Is(term));
    }

    // ---- trying

    /// Does this and then takes back everything that it bound. Terms made meanwhile stay, which is harmless.
    pub fn trying<X>(&mut self, f: impl FnOnce(&mut Self) -> X) -> X {
        let mark = self.mark();
        let result = f(self);
        self.undo(mark);
        result
    }
    /// Does this, and takes back everything that it bound if it says no.
    pub fn trying_to(&mut self, f: impl FnOnce(&mut Self) -> bool) -> bool {
        let mark = self.mark();
        let holds = f(self);
        if !holds {
            self.undo(mark);
        }
        holds
    }

    pub(crate) fn mark(&self) -> Mark {
        Mark {
            values: self.variables.values.len(),
            trail: self.variables.trail.len(),
            bound: self.variables.bound.len(),
            lifetime_vars: self.for_lifetimes.levels.len(),
            relations: self.for_lifetimes.relations.len(),
        }
    }
    pub(crate) fn undo(&mut self, mark: Mark) {
        let variables = &mut self.variables;
        if variables.trail.len() > mark.trail {
            variables.undone_at = variables.bindings;
        }
        for (i, before) in variables.trail.drain(mark.trail..).rev() {
            if (i as usize) < mark.values {
                variables.values[i as usize] = before;
            }
        }
        variables.values.truncate(mark.values);
        variables.bound.truncate(mark.bound);
        self.for_lifetimes.levels.truncate(mark.lifetime_vars);
        self.for_lifetimes.relations.truncate(mark.relations);
    }

    pub(super) fn save(&self, since: Mark, verdict: Verdict, rest: Vec<Pending>) -> Saved {
        let variables = &self.variables;
        let changed = variables.trail[since.trail..].iter().map(|&(i, _)| i);
        let mut old: Vec<u32> = changed.filter(|&i| (i as usize) < since.values).collect();
        old.sort();
        old.dedup();
        Saved {
            old: old.into_iter().map(|i| (i, variables.value(i))).collect(),
            new: variables.values[since.values..].to_vec(),
            relations: self.for_lifetimes.relations[since.relations..].to_vec(),
            lifetime_vars: self.for_lifetimes.levels[since.lifetime_vars..].to_vec(),
            verdict,
            rest,
        }
    }
    /// Makes the bindings of a try again: its verdict, and the goals that were left.
    pub(super) fn redo(&mut self, saved: Saved) -> (Verdict, Vec<Pending>) {
        self.variables.bindings += 1;
        for (i, value) in saved.old {
            self.variables.set(i, value);
        }
        self.variables.values.extend(saved.new);
        self.for_lifetimes.relations.extend(saved.relations);
        self.for_lifetimes.levels.extend(saved.lifetime_vars);
        (saved.verdict, saved.rest)
    }
}
