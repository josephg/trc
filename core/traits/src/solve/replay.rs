//! Lifetimes, asked for only by who cares: the chosen proof of an answer is gone over once with the lifetimes as they
//! are written, no candidate is looked for, and the result is kept with the answer.
use super::{confirm::Candidate, placeholders::free_lifetimes, Asker, Lifetimes, Lowest, Pending, Question, Relation};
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
        let kept = |id| table.get(id).made().and_then(|made| made.lifetimes.get());
        if let Some((id, there)) = id.and_then(|id| Some((id, kept(id)?))) {
            let read = Read::lifetimes(Known::index(self.rules, self.mode), id);
            self.items.note(read);
            if there.is_late {
                self.items.use_late(read);
            }
            return there.rules.clone();
        }
        // A proof that rests on itself says nothing new.
        if let Some(i) = self.replayed.iter().position(|asked| *asked == (goal, env)) {
            self.replays_rest_on.include(Lowest(Some(i)));
            return Box::new([]);
        }
        let at = self.replayed.len();
        self.replayed.push((goal, env));
        let read_before = self.items.begin();
        let before = std::mem::take(&mut self.replays_rest_on);
        self.counts.replays += 1;
        let rules = self.replay(goal, env);
        self.replayed.pop();
        let rests_on = std::mem::replace(&mut self.replays_rest_on, before);
        // One that rests on another that is still gone over may lack what follows from that. All others are kept, so
        // that none is gone over twice, and it does not matter which was asked first.
        if rests_on.is_below(at) {
            self.replays_rest_on.include(rests_on);
        } else if let Some(id) = id.filter(|_| !self.items.is_own_since(read_before)) {
            let reads = self.items.take_since(read_before, &[]);
            let is_late = reads.contains(&Read::late());
            let found = OfLifetimes { rules: rules.clone(), is_late, reads };
            table.put_lifetimes(id, found);
            self.items.note(Read::lifetimes(Known::index(self.rules, self.mode), id));
            self.hand_up(is_late);
            return rules;
        }
        self.items.group_since(read_before);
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
        // What is left out may be any lifetime each time: it leads from none to another.
        let erased = self.terms.global.erased();
        relations.retain(|relation| !relation.sides.contains(&erased));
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
    /// A term with its associated types replaced, and the relations that this leads to.
    pub fn normal_with_lifetimes(&mut self, term: Term, env: EnvId) -> (Term, Vec<Relation>) {
        let mut is = term;
        let relations = self.while_replaying(|a| {
            let mut out = vec![];
            is = a.normalize(term, &Pending::new(term, env), &mut out);
            a.work_on(out);
            is = a.resolve(is);
        });
        (is, relations)
    }
    /// A declared term as it is written, with these arguments.
    pub fn written_with(&mut self, scheme: Scheme, arguments: &[Term]) -> Term {
        let lifetimes = std::mem::replace(&mut self.lifetimes, Lifetimes::Replayed);
        let term = self.instantiate(scheme, arguments);
        self.lifetimes = lifetimes;
        term
    }
    /// The term with a new variable for each lifetime that it leaves out.
    pub fn with_new_lifetimes(&mut self, term: Term) -> Term {
        self.with_lifetime_variables(term)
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
