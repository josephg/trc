//! Which candidate answers a goal about a trait.
use super::{confirm::Candidate, variables::Saved, Asker, Gap, Pending, NESTING};
use crate::{heads::*, ids::*, items::*, known::*, term::*, terms::Terms};

pub(super) enum Selected {
    /// The one that counts, and what came of trying it if it was tried.
    One(Candidate, Option<Box<Saved>>),
    /// More must be known first.
    Ambiguous,
    None,
    TooDeep,
}

impl Selected {
    fn or_none(last: Option<Candidate>) -> Self {
        last.map_or(Selected::None, |c| Selected::One(c, None))
    }
}

/// What the compiler itself says about a goal.
pub(super) enum BuiltIn {
    /// Nothing, or these.
    Candidates(Vec<Candidate>),
    /// More must be known first.
    Unknown,
}

/// What the declaration of an associated or opaque type says about it.
pub struct Declared {
    pub fact: Term,
    /// It is a bound on the type itself, not on one that it is within.
    pub own: bool,
}

/// A goal about a trait.
#[derive(Clone, Copy)]
struct TraitGoal<'a> {
    goal: Term,
    id: TraitId,
    is_negative: bool,
    /// What `Self` is so far.
    me: Term,
    its_trait: &'a Trait,
}

impl TraitGoal<'_> {
    fn is_sized(&self) -> bool {
        matches!(self.its_trait.lang, Some(LangTrait::Sized | LangTrait::MetaSized))
    }
}

/// Bounds that prove a goal.
#[derive(Default)]
struct ByBounds {
    /// Those that name a parameter or stand under `for`.
    local: Vec<Candidate>,
    /// Those that hold everywhere or nowhere: an impl goes before them.
    global: Vec<Candidate>,
}

impl<'w, I: Items> Asker<'w, I> {
    pub(super) fn select(&mut self, goal: Term, p: &Pending) -> Selected {
        if self.nesting >= NESTING {
            self.note_deep();
            self.trace(|a| format!("nested too deep: {}", a.show(goal)));
            self.gap(Gap::NestedTooDeep);
            return Selected::TooDeep;
        }
        self.nesting += 1;
        let selected = self.select_in(goal, p);
        self.nesting -= 1;
        selected
    }
    fn select_in(&mut self, goal: Term, p: &Pending) -> Selected {
        self.counts.searched += 1;
        if self.is_replaying() {
            if let Some(candidate) = self.replayed_candidate(goal, p.env) {
                return Selected::One(candidate, None);
            }
        }
        let (id, is_negative) = match self.terms.kind(goal) {
            Kind::Trait(id) => (id, false),
            Kind::NotTrait(id) => (id, true),
            kind => unreachable!("{kind:?} is not about a trait"),
        };
        let me = self.shallow(self.terms.child(goal, 0));
        let Some(its_trait) = self.items.trait_(id) else {
            self.gap(Gap::UnknownTrait);
            return Selected::None;
        };
        if matches!(self.terms.kind(me), Kind::TypeVar(_) | Kind::Error) {
            return Selected::Ambiguous;
        }
        let g = TraitGoal { goal, id, is_negative, me, its_trait };
        let is_open = self.terms.has(goal, Flags::VAR);
        let is_by_type = its_trait.is_auto || its_trait.is_implicit;

        let built_in = if is_negative {
            BuiltIn::Candidates(vec![])
        } else {
            self.built_in(its_trait, id, goal, me)
        };
        if self.mode == Mode::Overlap && !self.is_knowable(goal) && !self.fails_a_supertrait(goal, p) {
            return Selected::Ambiguous;
        }
        if let BuiltIn::Candidates(all) = &built_in {
            if let Some(selected) = all.first().and_then(|first| self.before_bounds(&g, first, p)) {
                return selected;
            }
        }
        let mut declared = if is_negative {
            vec![]
        } else {
            self.by_declaration(&g, p)
        };
        if is_by_type && declared.iter().any(|(_, own)| *own) {
            declared.retain(|(_, own)| *own);
            if declared.len() > 1 && is_open {
                return Selected::Ambiguous;
            }
            return Selected::One(declared.swap_remove(0).0, None);
        }
        let ByBounds { mut local, mut global } = self.by_bounds(&g, p);
        if let Some(bound) = local.pop() {
            let is_only = local.is_empty() && global.is_empty();
            return if is_only {
                Selected::One(bound, None)
            } else {
                Selected::Ambiguous
            };
        }
        if !declared.is_empty() {
            if declared.len() > 1 && is_open {
                return Selected::Ambiguous;
            }
            return Selected::One(declared.swap_remove(0).0, None);
        }

        // Everything else: `dyn` types, built-in rules, impls.
        let BuiltIn::Candidates(mut all) = built_in else {
            return Selected::Ambiguous;
        };
        if self.terms.kind(me) == Kind::Dyn && !g.is_sized() && !is_negative {
            self.by_dyn_type(&g, p, &mut all);
        }
        let bound = global.pop();
        let impls = self.impls_for(id, goal, me);
        if all.is_empty() && !its_trait.is_marker && !self.items.has_special(id) {
            return self.select_impl(&g, impls, bound, p);
        }
        for id in impls {
            if self.impl_fits(id, &g) {
                all.push(Candidate::by_impl(id));
            }
        }
        if all.is_empty() {
            return Selected::or_none(bound);
        }
        if all.len() == 1 && bound.is_none() {
            return Selected::or_none(all.pop());
        }
        self.try_each(&g, all, bound, p)
    }

    /// An impl that somebody may add counts, unless something that the trait itself demands is a no.
    fn fails_a_supertrait(&mut self, goal: Term, p: &Pending) -> bool {
        let above = self.supertraits(goal);
        above.into_iter().skip(1).any(|goal| self.probe(p.nested(goal)) == Verdict::No)
    }

    /// A built-in rule that goes before all bounds: that something is `Sized`, and for the new solver what surely
    /// holds. The old solver takes the first only when it surely holds, for else a bound may still be what counts.
    fn before_bounds(&mut self, g: &TraitGoal, candidate: &Candidate, p: &Pending) -> Option<Selected> {
        if !g.is_sized() && !(self.rules == Rules::New && candidate.is_certain) {
            return None;
        }
        let chosen = || Some(Selected::One(candidate.clone(), None));
        if candidate.is_certain || !self.may_be_a_bound(g, p) {
            return chosen();
        }
        let verdict = self.trying(|a| {
            let mut goals = vec![];
            if a.confirm(candidate, g.goal, p, &mut goals) {
                a.work_on(goals).0
            } else {
                Verdict::No
            }
        });
        match verdict {
            Verdict::Yes => chosen(),
            Verdict::No => None,
            Verdict::Maybe | Verdict::TooDeep if self.rules == Rules::New => chosen(),
            Verdict::Maybe | Verdict::TooDeep => Some(Selected::Ambiguous),
        }
    }
    fn may_be_a_bound(&self, g: &TraitGoal, p: &Pending) -> bool {
        self.items.envs().get(p.env).clauses().iter().any(|clause| {
            let inner = self.terms.inside_for(clause.erased);
            self.is_fact_about(inner, g) && self.fact_may_fit(self.terms.child(inner, 0), self.terms.child(g.goal, 0))
        })
    }
    /// Whether a fact, without its `for`, is about the trait of the goal. What is `Sized` is `MetaSized`.
    fn is_fact_about(&self, fact: Term, g: &TraitGoal) -> bool {
        match self.terms.kind(fact) {
            Kind::NotTrait(id) => g.is_negative && id == g.id,
            Kind::Trait(id) if !g.is_negative => {
                let is_sized = || self.items.trait_(id).is_some_and(|t| t.lang == Some(LangTrait::Sized));
                id == g.id || g.its_trait.lang == Some(LangTrait::MetaSized) && is_sized()
            }
            _ => false,
        }
    }

    // ---- bounds

    /// What the declaration of an associated type, and of those that it is within, or of an opaque type says.
    pub fn declared_facts(&mut self, of: Term) -> Vec<Declared> {
        let mut facts = vec![];
        let (mut of, mut own) = (of, true);
        loop {
            let (bounds, inner_bounds, goes_on) = match self.terms.kind(of) {
                Kind::Assoc(id) => match self.items.assoc(id) {
                    Some(assoc) => (&assoc.bounds[..], &assoc.inner_bounds[..], true),
                    None => break,
                },
                Kind::Opaque(id) => match self.items.opaque(id) {
                    Some(opaque) => (opaque.bounds, opaque.inner_bounds, false),
                    None => break,
                },
                _ => break,
            };
            let arguments = self.children_of(of);
            for &bound in if own { bounds } else { inner_bounds } {
                let fact = self.instantiate(bound, &arguments);
                facts.push(Declared { fact: self.with_captures_of(of, fact), own });
            }
            if !goes_on {
                break;
            }
            own = false;
            of = self.shallow(arguments[0]);
        }
        facts
    }
    /// A bound names its opaque type without the lifetimes that this captures. A borrow checker asks with them: then it
    /// means the type `of` that was asked about.
    fn with_captures_of(&mut self, of: Term, fact: Term) -> Term {
        let (Kind::Opaque(id), count) = (self.terms.kind(of), self.terms.children(of).len()) else {
            return fact;
        };
        let is_short = |terms: &Terms, part| terms.kind(part) == Kind::Opaque(id) && terms.children(part).len() < count;
        let mut subject = self.terms.inside_for(fact);
        while let Some(first) = self.terms.children(subject).first().filter(|_| !is_short(&self.terms, subject)) {
            subject = *first
        }
        if !is_short(&self.terms, subject) {
            return fact;
        }
        self.terms.map(fact, &mut |terms, part, depth| {
            if is_short(terms, part) {
                return Some(terms.inwards(of, depth));
            }
            (!terms.has(part, Flags::OPAQUE)).then_some(part)
        })
    }
    /// Bounds of the type's own declaration that prove the goal, and whether each is about the type itself.
    fn by_declaration(&mut self, g: &TraitGoal, p: &Pending) -> Vec<(Candidate, bool)> {
        if !matches!(self.terms.kind(g.me), Kind::Assoc(_) | Kind::Opaque(_)) {
            return vec![];
        }
        let is_new = self.rules == Rules::New;
        let (mut found, mut seen, mut facts) = (vec![], vec![], vec![]);
        for (place, Declared { fact, own }) in self.declared_facts(g.me).into_iter().enumerate() {
            if !self.is_fact_about(self.terms.inside_for(fact), g) {
                continue;
            }
            let (fits, form) = self.trying(|a| {
                let opened = a.open_fact(fact);
                let opened = a.normalize(opened, p, &mut vec![]);
                let fits = a.unify_children(opened, g.goal);
                // Two that say the same about the goal are one for the new solver.
                let form = if is_new && a.resolve(g.goal) == g.goal {
                    g.goal
                } else {
                    a.resolve(opened)
                };
                (fits, form)
            });
            let form = self.resolve(form);
            if !fits || seen.contains(&form) {
                continue;
            }
            if !self.terms.has(form, Flags::VAR) || is_new && form == g.goal {
                seen.push(form);
            }
            facts.push(self.terms.erase(fact));
            found.push((Candidate::by_fact(Source::Declared { place: place as u32, own }, fact), own));
        }
        // `impl Of<'a> + Of<'b>` is `Of<'c>` by either, so neither says what `'c` is.
        if self.is_replaying() && facts.len() > 1 && facts.iter().all(|other| *other == facts[0]) {
            found.truncate(1);
            found[0].0 = Candidate::by_fact(found[0].0.source, g.goal)
        }
        found
    }
    /// Bounds in scope that prove the goal.
    fn by_bounds(&mut self, g: &TraitGoal, p: &Pending) -> ByBounds {
        let mut found = ByBounds::default();
        let mut seen: Vec<&[Term]> = vec![];
        let global_terms = self.terms.global;
        let clauses = self.items.envs().get(p.env).clauses();
        for (place, &clause) in clauses.iter().enumerate() {
            let inner = self.terms.inside_for(clause.erased);
            if !self.is_fact_about(inner, g) {
                continue;
            }
            let pairs = self.terms.children(inner).iter().zip(self.terms.children(g.goal));
            if !pairs.into_iter().all(|(&a, &b)| self.fact_may_fit(a, b)) {
                continue;
            }
            let fact = self.form_of(clause);
            let mark = self.mark();
            let opened = self.open_fact(fact);
            let fits = self.unify_children(opened, g.goal) && !self.leaks(mark.relations, p.floor);
            self.undo(mark);
            let as_written = global_terms.children(self.terms.inside_for(clause.written));
            if !fits || seen.contains(&as_written) {
                continue;
            }
            seen.push(as_written);
            let is_local = self.terms.has(clause.written, Flags::PARAM.or(Flags::NAMED))
                || matches!(self.terms.kind(clause.written), Kind::ForAll(_));
            let candidate = Candidate::by_fact(Source::Env(place as u32), fact);
            if is_local {
                found.local.push(candidate);
            } else {
                found.global.push(candidate);
            }
        }
        found
    }

    /// What a `dyn` type has because of the traits that it names.
    fn by_dyn_type(&mut self, g: &TraitGoal, p: &Pending, found: &mut Vec<Candidate>) {
        let parts = self.children_of(g.me);
        if g.its_trait.is_auto && parts[1..].iter().any(|&part| self.terms.kind(part) == Kind::DynAuto(g.id)) {
            found.push(Candidate::if_all(vec![]).uncertain());
            return;
        }
        for &part in &parts[1..] {
            let Kind::DynTrait(id, lifetimes) = self.terms.kind(part) else {
                continue;
            };
            if !self.items.allows_objects(id) {
                return;
            }
            let some = self.some_lifetimes(lifetimes);
            let mut arguments = vec![g.me];
            for &argument in self.children_of(part).iter() {
                arguments.push(self.terms.open(argument, &some));
            }
            let main = self.terms.make(Kind::Trait(id), &arguments);
            for (place, above) in self.supertraits(main).into_iter().enumerate() {
                if self.terms.kind(self.terms.inside_for(above)) != Kind::Trait(g.id) {
                    continue;
                }
                let fits = self.trying(|a| {
                    let fact = a.open_fact(above);
                    let fact = a.normalize(fact, p, &mut vec![]);
                    a.unify_children(fact, g.goal)
                });
                if fits {
                    found.push(Candidate::by_fact(Source::Object(place as u32), above));
                }
            }
        }
    }

    // ---- impls

    /// The impls of a trait whose heads may fit a goal, one after the other as they are asked for.
    fn impls_for(&mut self, of: TraitId, goal: Term, me: Term) -> impl Iterator<Item = ImplId> + use<'w, I> {
        let kind = self.terms.kind(me);
        let print = Print::of(&self.terms, goal, |t| self.shallow(t));
        let is_possible = move |p: &Primitive| match kind {
            Kind::IntVar(_) => p.is_integer(),
            Kind::FloatVar(_) => p.is_float(),
            _ => false,
        };
        let numbers = Primitive::ALL.into_iter().filter(is_possible).map(Head::Primitive);
        self.items
            .impls_like(of, Head::of(&self.terms, me).into_iter().chain(numbers), print)
    }
    fn impl_fits(&mut self, id: ImplId, g: &TraitGoal) -> bool {
        self.counts.looked += 1;
        let an_impl = self.items.header(id);
        if an_impl.is_default || an_impl.is_negative != g.is_negative || !self.may_fit(an_impl.head.erased, g.goal) {
            return false;
        }
        let view_matters = g.goal.is_local() || self.settings.strict_view;
        if view_matters && self.sees.is_some_and(|crates| !crates.contains(an_impl.krate)) {
            return false;
        }
        if self.settings.without == Some(id) {
            return false;
        }
        self.counts.fit += 1;
        true
    }
    /// If there are only impls, and none goes before another. One is chosen as it is; of several, two that may hold
    /// settle it: nothing further on can change that.
    fn select_impl(
        &mut self,
        g: &TraitGoal,
        mut impls: impl Iterator<Item = ImplId>,
        bound: Option<Candidate>,
        p: &Pending,
    ) -> Selected {
        let Some(first) = impls.find(|&id| self.impl_fits(id, g)) else {
            return Selected::or_none(bound);
        };
        let mut next = impls.find(|&id| self.impl_fits(id, g));
        if next.is_none() && bound.is_none() {
            return Selected::One(Candidate::by_impl(first), None);
        }
        let (mut held, mut ran_deep, mut now) = (None, false, first);
        loop {
            let candidate = Candidate::by_impl(now);
            if let Some(saved) = self.trial(&candidate, g.goal, p) {
                if held.is_some() {
                    return Selected::Ambiguous;
                }
                ran_deep |= saved.verdict == Verdict::TooDeep;
                held = Some((candidate, saved));
            }
            let Some(id) = next else { break };
            now = id;
            next = impls.find(|&id| self.impl_fits(id, g));
        }
        match (held, bound) {
            (Some((candidate, saved)), _) => Selected::One(candidate, Some(Box::new(saved))),
            (None, Some(bound)) => Selected::One(bound, None),
            (None, None) if ran_deep => Selected::TooDeep,
            (None, None) => Selected::None,
        }
    }

    // ---- several candidates

    /// What would follow if this candidate were chosen; `None`: it cannot be.
    fn trial(&mut self, candidate: &Candidate, goal: Term, p: &Pending) -> Option<Saved> {
        self.counts.trials += 1;
        let mark = self.mark();
        let (mut goals, mut saved) = (vec![], None);
        if self.confirm(candidate, goal, p, &mut goals) {
            let (verdict, rest) = self.for_the_verdict(|a| a.work_on(goals));
            if verdict != Verdict::No && !self.leaks(mark.relations, p.floor) {
                saved = Some(self.save(mark, verdict, rest));
            }
        }
        self.undo(mark);
        saved
    }
    fn try_each(&mut self, g: &TraitGoal, all: Vec<Candidate>, bound: Option<Candidate>, p: &Pending) -> Selected {
        let specialises_none = |c: &Candidate| match c.source {
            Source::Impl(id) => self.items.impl_(id).wider.is_empty(),
            _ => false,
        };
        let two_settle_it = !g.its_trait.is_marker && all.iter().all(specialises_none);
        let (mut left, mut ran_deep) = (vec![], false);
        for candidate in all {
            if let Some(saved) = self.trial(&candidate, g.goal, p) {
                ran_deep |= saved.verdict == Verdict::TooDeep;
                left.push((candidate, saved));
            }
            if two_settle_it && left.len() == 2 {
                return Selected::Ambiguous;
            }
        }
        if left.is_empty() {
            return match bound {
                None if ran_deep => Selected::TooDeep,
                bound => Selected::or_none(bound),
            };
        }
        self.winnow(left, g)
    }
    fn winnow(&self, mut left: Vec<(Candidate, Saved)>, g: &TraitGoal) -> Selected {
        let choose = |mut left: Vec<(Candidate, Saved)>, i| {
            let (candidate, saved) = left.swap_remove(i);
            Selected::One(candidate, Some(Box::new(saved)))
        };
        if left.len() == 1 {
            return choose(left, 0);
        }
        let is_open = self.terms.has(g.goal, Flags::VAR);
        let any_will_do = |left: &[(Candidate, Saved)]| {
            left.iter().all(|(c, _)| c.source == Source::BuiltIn) || g.its_trait.is_marker && !is_open
        };
        if self.mode == Mode::Overlap {
            return if any_will_do(&left) {
                choose(left, 0)
            } else {
                Selected::Ambiguous
            };
        }
        // The narrower impl wins, once it surely holds.
        let mut i = 0;
        while i < left.len() {
            let is_beaten = match left[i].0.source {
                Source::Impl(wide) => left.iter().any(|(c, saved)| match c.source {
                    Source::Impl(narrow) => {
                        narrow != wide
                            && saved.verdict == Verdict::Yes
                            && self.items.impl_(narrow).wider.contains(&wide)
                    }
                    _ => false,
                }),
                _ => false,
            };
            if is_beaten {
                left.remove(i);
            } else {
                i += 1;
            }
        }
        if left.len() == 1 {
            return choose(left, 0);
        }
        let is_object = |(c, _): &(Candidate, Saved)| matches!(c.source, Source::Object(_));
        if let Some(i) = left.iter().position(is_object) {
            let has_several = left.iter().filter(|c| is_object(c)).count() > 1;
            let has_impl = left.iter().any(|(c, _)| matches!(c.source, Source::Impl(_)));
            return if is_open && (has_several || has_impl) {
                Selected::Ambiguous
            } else {
                choose(left, i)
            };
        }
        if any_will_do(&left) {
            choose(left, 0)
        } else {
            Selected::Ambiguous
        }
    }
}
