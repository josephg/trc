//! Lifetimes, asked for only by who cares: the chosen proof of an answer is gone over once with the lifetimes as they
//! are written, no candidate is looked for, and the result is kept with the answer.
use super::{confirm::Candidate, placeholders::free_lifetimes, Asker, Lifetimes, Pending, Question, Relation};
use crate::{ids::*, items::*, known::*, lifetimes::*, reads::Read, term::*};
use rustc_hash::FxHashMap;

impl<I: Items> Asker<'_, I> {
    /// The rules of the answer to a question, worked out at the first request.
    pub fn rules_of(&mut self, question: Question, env: EnvId) -> Box<[Rule]> {
        self.rules_of_goal(question.goal(), env)
    }
    fn rules_of_goal(&mut self, goal: Term, env: EnvId) -> Box<[Rule]> {
        let env = self.cut_env(goal, env);
        self.answer(goal, env, 0);
        let table = self.table();
        let id = table.find(self.terms.node(goal), goal, env);
        let kept = |id| table.get(id).lifetimes.get();
        if let Some((id, there)) = id.and_then(|id| Some((id, kept(id)?))) {
            self.items.note(Read::lifetimes(Known::index(self.rules, self.mode), id));
            return there.rules.clone();
        }
        // A proof that rests on itself says nothing new.
        if self.replayed.contains(&(goal, env)) {
            return Box::new([]);
        }
        self.replayed.push((goal, env));
        self.counts.replays += 1;
        let reads = self.items.swap_reads(vec![]);
        let rules = self.replay(goal, env);
        let mut its_reads = self.items.swap_reads(reads);
        self.replayed.pop();
        // One that is within another may lack what rests on that.
        if self.replayed.is_empty() {
            if let Some(id) = id {
                self.items.tidy(&mut its_reads);
                let found = OfLifetimes { rules: rules.clone(), reads: its_reads.into() };
                let _ = table.get(id).lifetimes.set(found);
                self.items.note(Read::lifetimes(Known::index(self.rules, self.mode), id));
                return rules;
            }
        }
        let read = self.items.group(its_reads);
        self.items.note_some(read);
        rules
    }
    fn replay(&mut self, goal: Term, env: EnvId) -> Box<[Rule]> {
        let with_lifetimes = self.with_lifetime_variables(goal);
        let mut value = None;
        let mut relations = self.while_replaying(|a| {
            value = a.work(with_lifetimes, &Pending::normalized(with_lifetimes, env)).2;
        });
        let mut ends = vec![];
        free_lifetimes(&self.terms, with_lifetimes, &mut ends);
        if let Some(value) = value {
            let value = self.resolve(value);
            free_lifetimes(&self.terms, value, &mut ends);
        }
        let mut places: FxHashMap<Term, Vec<Side>> = FxHashMap::default();
        for (i, &end) in ends.iter().enumerate() {
            places.entry(end).or_default().push(Side::At(i as u16));
            // The same lifetime at two places is related even if nothing else speaks of it.
            relations.push(Relation::equal(end, end));
        }
        rules_from(&relations, |t| {
            let mut sides = places.get(&t).cloned().unwrap_or_default();
            sides.extend(Side::of(&self.terms, t));
            sides
        })
    }
    /// The relations that come up meanwhile.
    fn while_replaying(&mut self, f: impl FnOnce(&mut Self)) -> Vec<Relation> {
        let before = std::mem::take(&mut self.for_lifetimes.relations);
        let lifetimes = std::mem::replace(&mut self.lifetimes, Lifetimes::Replayed);
        f(self);
        self.lifetimes = lifetimes;
        std::mem::replace(&mut self.for_lifetimes.relations, before)
    }
    /// The relations that the proof of a goal leads to, which is asked with its lifetimes.
    pub fn relations_of(&mut self, goal: Term, env: EnvId) -> Vec<Relation> {
        self.while_replaying(|a| {
            a.work_on(vec![Pending::new(goal, env)]);
        })
    }
    /// What "a type outlives a lifetime" says of the lifetimes and parameters in the type.
    pub fn parts_that_outlive(&mut self, term: Term) -> Vec<Term> {
        let lifetimes = std::mem::replace(&mut self.lifetimes, Lifetimes::Replayed);
        let mut parts = vec![];
        self.add_parts_that_outlive(term, &mut parts);
        self.lifetimes = lifetimes;
        parts
    }

    // ---- while a proof is gone over

    /// Notes the rules, with these lifetimes at the places that they speak of.
    fn apply(&mut self, rules: &[Rule], ends: &[Term]) {
        for &Rule(longer, shorter) in rules {
            let mut term = |side| match side {
                Side::At(i) => ends[i as usize],
                Side::Static => self.terms.make(Kind::Static, &[]),
                Side::Named(i) => self.terms.make(Kind::Named(i), &[]),
                Side::Type(t) => t,
            };
            let (longer, shorter) = (term(longer), term(shorter));
            if longer != shorter {
                self.for_lifetimes.relations.push(Relation::outlives(longer, shorter));
            }
        }
    }
    /// The goal without its lifetimes, if it has no variables.
    fn erased_question(&mut self, goal: Term) -> Option<Term> {
        if self.terms.has(goal, Flags::VAR) {
            return None;
        }
        let erased = self.terms.erase(goal);
        (!erased.is_local()).then_some(erased)
    }
    /// Notes what a goal about a trait demands of its lifetimes; no if it has variables.
    pub(super) fn apply_rules_of(&mut self, goal: Term, env: EnvId) -> bool {
        let Some(erased) = self.erased_question(goal) else {
            return false;
        };
        let rules = self.rules_of_goal(erased, env);
        let mut ends = vec![];
        free_lifetimes(&self.terms, goal, &mut ends);
        self.apply(&rules, &ends);
        true
    }
    /// The value of an associated type with lifetimes, about which the relations are noted.
    pub(super) fn value_with_lifetimes(&mut self, assoc_type: Term, env: EnvId) -> Option<Term> {
        let erased = self.erased_question(assoc_type)?;
        let env = self.cut_env(erased, env);
        let value = self.answer(erased, env, 0).value?;
        if value == erased {
            return Some(assoc_type);
        }
        let rules = self.rules_of_goal(erased, env);
        let value = self.with_lifetime_variables(value);
        let mut ends = vec![];
        free_lifetimes(&self.terms, assoc_type, &mut ends);
        free_lifetimes(&self.terms, value, &mut ends);
        self.apply(&rules, &ends);
        Some(value)
    }
    /// The candidate that the erased question chose.
    pub(super) fn replayed_candidate(&mut self, goal: Term, env: EnvId) -> Option<Candidate> {
        let erased = self.erased_question(goal)?;
        match self.answer(erased, env, 0).by? {
            Source::Impl(id) => Some(Candidate::by_impl(id)),
            Source::Env(place) => {
                let env = self.cut_env(erased, env);
                let bound = self.items.envs().get(env).clauses()[place as usize].written;
                Some(Candidate::by_fact(Source::Env(place), bound))
            }
            Source::Declared { .. } | Source::BuiltIn | Source::Object(_) => None,
        }
    }
}
