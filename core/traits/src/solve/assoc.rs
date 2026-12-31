//! Associated types: what they stand for.
use super::{select::Selected, steps::Step, Asker, Gap, Pending, Replaced};
use crate::{ids::*, items::*, known::*, term::*, terms::Terms};

/// What an associated type stands for.
pub(super) enum Projected {
    /// This, if the goals hold.
    Is(Term, Vec<Pending>),
    /// Itself: nobody can say more.
    Rigid,
    Ambiguous,
    No,
    TooDeep,
}

impl<I: Items> Asker<'_, I> {
    /// Replaces associated types by what they stand for; what cannot be said yet becomes a variable, and a goal in
    /// `out`. `p`: the goal for whose sake it is done, or for a type of the body any with its bounds.
    pub fn normalize(&mut self, term: Term, p: &Pending, out: &mut Vec<Pending>) -> Term {
        let what = if self.mode == Mode::Code {
            Flags::ASSOC.or(Flags::OPAQUE)
        } else {
            Flags::ASSOC
        };
        if !self.terms.has(term, what) {
            return term;
        }
        if !self.may_remember_normal(term, p.depth) {
            return self.normalize_in(term, p, out, what, &mut Replaced::default());
        }
        if let Some(there) = self.known_normal(term, p.env) {
            return there;
        }
        let before = out.len();
        let new = self.normalize_in(term, p, out, what, &mut Replaced::default());
        if out.len() == before {
            self.remember_normal(term, p.env, new);
        }
        new
    }
    /// A term without variables with its associated types replaced, if nothing has to be asked for that.
    pub(super) fn plainly_normal(&mut self, term: Term, env: EnvId, depth: u16) -> Option<Term> {
        if !self.may_remember_normal(term, depth) {
            return None;
        }
        let mark = self.mark();
        let mut out = vec![];
        let is = self.normalize(term, &Pending::new(term, env), &mut out);
        if out.is_empty() && !is.is_local() {
            return Some(is);
        }
        self.undo(mark);
        None
    }
    pub(super) fn normalize_all(&mut self, all: &[Term], p: &Pending, out: &mut Vec<Pending>) -> Vec<Term> {
        all.iter().map(|&t| self.normalize(t, p, out)).collect()
    }
    fn normalize_in(
        &mut self,
        term: Term,
        p: &Pending,
        out: &mut Vec<Pending>,
        what: Flags,
        done: &mut Replaced,
    ) -> Term {
        if !self.terms.has(term, what) {
            return term;
        }
        if let Some(there) = done.get(term) {
            return there;
        }
        let new = self.normalize_part(term, p, out, what, done);
        done.insert(term, new);
        new
    }
    fn normalize_part(
        &mut self,
        term: Term,
        p: &Pending,
        out: &mut Vec<Pending>,
        what: Flags,
        done: &mut Replaced,
    ) -> Term {
        const FEW: usize = 7;
        let children = self.children_of(term);
        let (mut few, mut many) = ([term; FEW], vec![]);
        let new = if children.len() > FEW {
            many.resize(children.len(), term);
            &mut many[..]
        } else {
            &mut few[..children.len()]
        };
        for (new, &child) in new.iter_mut().zip(children.iter()) {
            *new = self.normalize_in(child, p, out, what, done);
        }
        let kind = match self.terms.kind(term) {
            // `for<'a> fn(T::This<'a>)` has come to `for<'a> fn(u32)`, which is `fn(u32)`.
            Kind::FnPointer(header, 1..) if *new != *children && !new.iter().any(|part| self.terms.is_open(*part)) => {
                Kind::FnPointer(header, 0)
            }
            kind => kind,
        };
        let term = if *new == *children {
            term
        } else {
            self.terms.make(kind, new)
        };
        let stands_for_another = match kind {
            Kind::Assoc(_) => true,
            Kind::Opaque(_) => what.any_of(Flags::OPAQUE),
            _ => false,
        };
        if !stands_for_another {
            term
        } else if self.terms.is_open(term) {
            self.replace_under_binder(term, p, out)
        } else {
            self.replace(term, p, out)
        }
    }

    /// Under a binder: its lifetimes become constants for a moment.
    fn replace_under_binder(&mut self, term: Term, p: &Pending, out: &mut Vec<Pending>) -> Term {
        let mut bound = vec![];
        bound_outside(&self.terms, term, 0, &mut bound);
        let placeholders = self.new_placeholders(bound.len());
        let inside = self.terms.map(term, &mut |terms, t, depth| {
            let node = terms.node(t);
            if u16::from(node.outer) <= depth {
                return Some(t);
            }
            match node.kind {
                Kind::Bound(outwards, i) if outwards >= depth => bound
                    .iter()
                    .position(|&b| b == BoundOutside { outwards: outwards - depth, i })
                    .map(|at| placeholders[at]),
                _ => None,
            }
        });
        let before = out.len();
        // The value of an impl has lifetimes of its own, which the placeholders are matched with: `type Item<'a> = &'a T`.
        let lifetimes = self.lifetimes;
        let relations = self.for_lifetimes.relations.len();
        self.begin_to_relate();
        let new = self.replace(inside, p, out);
        let new = self.resolve(new);
        let new = self.zonk(new);
        self.lifetimes = lifetimes;
        if !self.relates_lifetimes() {
            self.for_lifetimes.relations.truncate(relations);
            for goal in &mut out[before..] {
                goal.goal = self.without_trial(goal.goal);
            }
        }
        // Not told yet. A variable could not name the lifetimes of the binder, so it stays as it is, as with rustc:
        // `opt_normalize_projection_term` gives nothing.
        if self.is_type_var(new) && self.rules == Rules::Old {
            out.truncate(before);
            return term;
        }
        if !self.terms.has(new, Flags::PLACEHOLDER) {
            return new;
        }
        self.terms.map(new, &mut |terms, t, depth| {
            if !terms.has(t, Flags::PLACEHOLDER) {
                return Some(t);
            }
            if !matches!(terms.kind(t), Kind::Placeholder(_)) {
                return None;
            }
            let Some(at) = placeholders.iter().position(|&p| p == t) else {
                return Some(t);
            };
            let BoundOutside { outwards, i } = bound[at];
            Some(terms.make(Kind::Bound(outwards + depth, i), &[]))
        })
    }

    /// A new variable for what an associated type or constant will be.
    fn value_variable(&mut self, assoc: AssocId) -> Term {
        let is_type = self.items.assoc(assoc).is_none_or(|a| a.is_type);
        self.variable(if is_type { VarKind::Type } else { VarKind::Const })
    }
    /// The goal that an associated type is this, for later.
    fn is_value(&mut self, assoc_type: Term, value: Term, p: &Pending) -> Pending {
        let goal = self.terms.make(Kind::Equal, &[assoc_type, value]);
        p.deeper().waiting(goal)
    }
    fn value_later(&mut self, id: AssocId, assoc_type: Term, p: &Pending, out: &mut Vec<Pending>) -> Term {
        let value = self.value_variable(id);
        out.push(self.is_value(assoc_type, value, p));
        value
    }

    fn replace(&mut self, term: Term, p: &Pending, out: &mut Vec<Pending>) -> Term {
        let id = match self.terms.kind(term) {
            Kind::Assoc(id) => id,
            Kind::Opaque(id) => {
                let Some(hidden) = self.items.hidden(id) else {
                    return term;
                };
                // One may lead to a larger one without end: `fn f() -> impl Sized { g(f) }`.
                if p.depth > self.settings.limit {
                    self.note_deep();
                    return term;
                }
                let p = &Pending { depth: p.depth + 1, ..p.clone() };
                let arguments = self.children_of(term);
                let hidden = self.instantiate(hidden, &arguments);
                return self.normalize(hidden, p, out);
            }
            kind => unreachable!("{kind:?} stands for itself"),
        };
        let term = self.resolve(term);
        if self.is_replaying() {
            if let Some(value) = self.value_with_lifetimes(term, p.env) {
                return value;
            }
        }
        let term = self.zonk(term);
        self.count_step();
        if self.is_past_deep() {
            return self.value_later(id, term, p, out);
        }
        if !term.is_local() {
            return self.replace_known(id, term, p, out);
        }
        if p.depth > self.settings.limit {
            self.note_deep();
            return self.value_later(id, term, p, out);
        }
        // Under `for` as well, if it names none of its lifetimes: those of the value are then as good as any from
        // outside.
        if !self.is_replaying() && !self.terms.has(term, Flags::PLACEHOLDER.or(Flags::LIFETIME_VAR)) {
            return self.replace_by_form(id, term, p, out);
        }
        match self.project(term, p) {
            Projected::Is(value, goals) => {
                out.extend(goals);
                self.normalize(value, &self.for_value(value, p), out)
            }
            Projected::Rigid => term,
            Projected::No => {
                let goal = self.trait_goal_of(term);
                out.push(p.with(goal));
                self.variable(VarKind::Type)
            }
            Projected::Ambiguous | Projected::TooDeep => self.value_later(id, term, p, out),
        }
    }
    /// One without variables.
    fn replace_known(&mut self, id: AssocId, term: Term, p: &Pending, out: &mut Vec<Pending>) -> Term {
        let found = self.answer(term, p.env, p.depth);
        match (found.verdict, found.value) {
            (Verdict::Yes, Some(value)) => value,
            // The value is known as soon as the impl is chosen, though what that needs may still be open: then the type
            // goes on with its value, and the condition waits.
            (Verdict::Maybe, Some(value)) => {
                out.push(self.is_value(term, value, p));
                value
            }
            (Verdict::No, _) => {
                let goal = self.trait_goal_of(term);
                out.push(p.with(goal));
                self.value_variable(id)
            }
            _ => self.value_later(id, term, p, out),
        }
    }
    /// Asked as a goal of its own, which is remembered: a chain of adapters names the item of the one before it several
    /// times at every link.
    fn replace_by_form(&mut self, id: AssocId, term: Term, p: &Pending, out: &mut Vec<Pending>) -> Term {
        let lifetimes = std::mem::replace(&mut self.lifetimes, super::Lifetimes::Erased);
        let value = self.value_variable(id);
        let goal = self.is_value(term, value, p);
        let wants_first = std::mem::take(&mut self.wants_first);
        let step = self.for_the_verdict(|a| a.ask_by_form(goal.goal, goal.clone()));
        self.wants_first = wants_first;
        self.lifetimes = lifetimes;
        match step {
            Step::Done => {}
            Step::No => {
                let trait_goal = self.trait_goal_of(term);
                out.push(p.with(trait_goal));
                out.push(goal);
            }
            Step::TooDeep | Step::Wait(_) | Step::More(_) => out.push(goal),
        }
        self.resolve(value)
    }

    /// The goal that the trait of an associated type holds.
    pub fn trait_goal_of(&mut self, assoc_type: Term) -> Term {
        let Kind::Assoc(id) = self.terms.kind(assoc_type) else {
            unreachable!("an associated type")
        };
        let Some(assoc) = self.items.assoc(id) else {
            return assoc_type;
        };
        let arguments = self.children_of(assoc_type);
        self.terms
            .make(Kind::Trait(assoc.of), &arguments[..self.arguments_of_trait(assoc)])
    }
    /// How many of an associated type's arguments are those of its trait.
    fn arguments_of_trait(&self, assoc: &Assoc) -> usize {
        self.items
            .trait_(assoc.of)
            .expect("the trait of an associated type")
            .params
            .len()
    }

    /// Replaces the associated types in a goal, but not the one that is itself the question.
    pub fn normalize_goal(&mut self, goal: Term, p: &Pending, out: &mut Vec<Pending>) -> Term {
        const ANY: Flags = Flags::ASSOC.or(Flags::OPAQUE);
        if !self.terms.has(goal, ANY) {
            return goal;
        }
        if self.terms.kind(goal) != Kind::Equal {
            return self.normalize(goal, p, out);
        }
        let (assoc_type, value) = (self.terms.child(goal, 0), self.terms.child(goal, 1));
        let arguments = self.children_of(assoc_type);
        if !self.terms.has(value, ANY) && !arguments.iter().any(|&a| self.terms.has(a, ANY)) {
            return goal;
        }
        let arguments = self.normalize_all(&arguments, p, out);
        let kind = self.terms.kind(assoc_type);
        let assoc_type = self.terms.make(kind, &arguments);
        let value = self.normalize(value, p, out);
        self.terms.make(Kind::Equal, &[assoc_type, value])
    }

    /// How deep the value of an associated type lies. If it names others, that is one move of those that rustc counts:
    /// `<A<T::X> as Tr>::X` for `T::X` has more to do each time.
    pub(super) fn for_value(&self, value: Term, p: &Pending) -> Pending {
        let more = if self.terms.has(value, Flags::ASSOC) { self.cost_of_move() } else { 1 };
        Pending { depth: p.depth.saturating_add(more), ..p.clone() }
    }

    // ---- what one stands for

    /// With what the associated type itself demands of its arguments.
    pub(super) fn project(&mut self, assoc_type: Term, p: &Pending) -> Projected {
        let Kind::Assoc(id) = self.terms.kind(assoc_type) else {
            unreachable!("an associated type")
        };
        let Some(assoc) = self.items.assoc(id) else {
            self.gap(Gap::UnknownAssoc);
            return Projected::Rigid;
        };
        let mut projected = self.project_in(id, assoc, assoc_type, p);
        if let Projected::Is(_, goals) = &mut projected {
            if !assoc.clauses.is_empty() {
                let arguments = self.children_of(assoc_type);
                for &clause in &assoc.clauses {
                    let goal = self.instantiate(clause, &arguments);
                    goals.push(p.nested(goal));
                }
            }
        }
        projected
    }
    fn project_in(&mut self, id: AssocId, assoc: &Assoc, assoc_type: Term, p: &Pending) -> Projected {
        let goal = self.trait_goal_of(assoc_type);
        let me = self.shallow(self.terms.child(assoc_type, 0));
        let candidate = match self.select(goal, p) {
            Selected::One(candidate, _) => candidate,
            Selected::Ambiguous => return Projected::Ambiguous,
            Selected::None => return Projected::No,
            Selected::TooDeep => return Projected::TooDeep,
        };
        // Bounds that say what it is go first: those in scope, then those of the type itself.
        if let Some(value) = self.value_by_env(id, assoc, assoc_type, p) {
            return value;
        }
        if let Some(value) = self.value_by_type(id, assoc, assoc_type, me, p) {
            return value;
        }
        match candidate.source {
            Source::Impl(by) => self.value_by_impl(id, assoc, by, assoc_type, goal, p),
            Source::BuiltIn => self.value_built_in(assoc.lang, me, goal, p, &candidate),
            Source::Env(_) | Source::Declared { .. } | Source::Object(_) => Projected::Rigid,
        }
    }
    /// Whether a fact is about the value of this associated type.
    fn is_about(&self, fact: Term, id: AssocId) -> bool {
        let inner = self.terms.inside_for(fact);
        self.terms.kind(inner) == Kind::Equal && self.terms.kind(self.terms.child(inner, 0)) == Kind::Assoc(id)
    }
    /// Whether a bound would settle one of the associated type's own arguments: then it stays undecided.
    fn settles_own(&self, assoc_type: Term, assoc: &Assoc) -> bool {
        let own = &self.terms.children(assoc_type)[self.arguments_of_trait(assoc)..];
        own.iter()
            .any(|&t| self.terms.kind(t).variable().is_some() && self.shallow(t) != t)
    }

    fn value_by_env(&mut self, id: AssocId, assoc: &Assoc, assoc_type: Term, p: &Pending) -> Option<Projected> {
        let env = self.items.envs().get(p.env);
        let mut found: Option<Term> = None;
        let mut several = false;
        for &clause in env.clauses() {
            if !self.is_about(clause.erased, id) {
                continue;
            }
            let about = self.terms.child(self.terms.inside_for(clause.erased), 0);
            if !self.may_fit(about, assoc_type) {
                continue;
            }
            let fact = self.form_of(clause);
            let (fits, settles) = self.trying(|a| {
                let opened = a.open_fact(fact);
                let fits = a.unify_children(a.terms.child(opened, 0), assoc_type);
                (fits, fits && a.settles_own(assoc_type, assoc))
            });
            if settles {
                return Some(Projected::Ambiguous);
            }
            if fits && found != Some(fact) {
                several |= found.is_some();
                found = Some(fact);
            }
        }
        if several {
            return Some(Projected::Ambiguous);
        }
        let opened = self.open_fact(found?);
        self.unify_children(self.terms.child(opened, 0), assoc_type);
        Some(Projected::Is(self.terms.child(opened, 1), vec![]))
    }

    /// By what the declaration of the type, itself an associated or opaque one, or a `dyn` type says.
    fn value_by_type(
        &mut self,
        id: AssocId,
        assoc: &Assoc,
        assoc_type: Term,
        me: Term,
        p: &Pending,
    ) -> Option<Projected> {
        let facts = match self.terms.kind(me) {
            Kind::Assoc(_) | Kind::Opaque(_) => self.declared_facts(me).into_iter().map(|f| f.fact).collect(),
            Kind::Dyn => self.dyn_facts(me, id),
            _ => return None,
        };
        let (mut hit, mut hits) = (None, 0);
        for fact in facts {
            if !self.is_about(fact, id) {
                continue;
            }
            let (fits, settles) = self.trying(|a| {
                let (about, _) = a.open_value_fact(fact, p, &mut vec![]);
                let fits = a.unify_children(about, assoc_type);
                (fits, fits && a.settles_own(assoc_type, assoc))
            });
            if settles {
                return Some(Projected::Ambiguous);
            }
            if fits {
                hits += 1;
                hit = hit.or(Some(fact));
                if !self.terms.has(assoc_type, Flags::VAR) {
                    break;
                }
            }
        }
        if hits > 1 || hits == 1 && self.may_be_of_bound(assoc_type, assoc.of, p) {
            return Some(Projected::Ambiguous);
        }
        let mut goals = vec![];
        let (about, value) = self.open_value_fact(hit?, p, &mut goals);
        self.unify_children(about, assoc_type);
        Some(Projected::Is(value, goals))
    }
    /// Whether a bound in scope is about the same trait, whose arguments aren't told yet: with `T::A: Into<u8>`
    /// declared and `where T::A: Into<N>`, it is not known whose `Into<_>` is meant.
    fn may_be_of_bound(&self, assoc_type: Term, of: TraitId, p: &Pending) -> bool {
        self.terms.has(assoc_type, Flags::VAR)
            && self.items.envs().get(p.env).clauses().iter().any(|clause| {
                let inner = self.terms.inside_for(clause.erased);
                self.terms.kind(inner) == Kind::Trait(of) && {
                    let mut pairs = self.terms.children(inner).iter().zip(self.terms.children(assoc_type));
                    pairs.all(|(&a, &b)| self.fact_may_fit(a, b))
                }
            })
    }
    /// The two sides of `A == B`, with the arguments of `A` normalized.
    fn open_value_fact(&mut self, fact: Term, p: &Pending, out: &mut Vec<Pending>) -> (Term, Term) {
        let opened = self.open_fact(fact);
        let (about, value) = (self.terms.child(opened, 0), self.terms.child(opened, 1));
        let arguments = self.children_of(about);
        let arguments = self.normalize_all(&arguments, p, out);
        let kind = self.terms.kind(about);
        (self.terms.make(kind, &arguments), value)
    }
    /// What a `dyn` type says about the value of one associated type.
    fn dyn_facts(&mut self, me: Term, id: AssocId) -> Vec<Term> {
        let parts = self.children_of(me);
        let is_wanted = |part: &Term| matches!(self.terms.kind(*part), Kind::DynAssoc(other, _) if other == id);
        let wanted: Vec<Term> = parts[1..].iter().copied().filter(is_wanted).collect();
        if wanted.is_empty() {
            return self.facts_above_dyn(me, id);
        }
        wanted.into_iter().map(|part| self.dyn_fact(part, me)).collect()
    }
    /// The same where the type doesn't write it, as a trait above has settled it: `dyn T` with `trait T: Fn() -> u8`.
    fn facts_above_dyn(&mut self, me: Term, id: AssocId) -> Vec<Term> {
        let Some((_, part)) = crate::heads::main_trait(&self.terms, me) else {
            return vec![];
        };
        let main = self.dyn_fact(part, me);
        let mut facts = vec![];
        for goal in self.supertraits(main) {
            let goal = self.open_fact(goal);
            let Kind::Trait(above) = self.terms.kind(goal) else {
                continue;
            };
            let Some(its_trait) = self.items.trait_(above) else {
                continue;
            };
            let arguments = self.children_of(goal);
            for &clause in &its_trait.supers {
                if self.is_about(clause.erased, id) {
                    facts.push(self.instantiate(clause, &arguments));
                }
            }
        }
        facts
    }

    fn value_by_impl(
        &mut self,
        id: AssocId,
        assoc: &Assoc,
        by: ImplId,
        assoc_type: Term,
        goal: Term,
        p: &Pending,
    ) -> Projected {
        let an_impl = self.items.impl_(by);
        let Some(item) = self.items.value_of_impl(by, id) else {
            // One that specializes others has what it leaves out from the nearest of them that says it.
            let has_it = |wide: &&ImplId| self.items.value_of_impl(**wide, id).is_some();
            if let Some(&wide) = an_impl.wider.iter().find(has_it) {
                return self.value_by_impl(id, assoc, wide, assoc_type, goal, p);
            }
            self.gap(Gap::ImplWithoutItem);
            return Projected::Rigid;
        };
        let sees_defaults = self.mode == Mode::Code && !self.terms.has(goal, Flags::PARAM);
        let is_open = !item.is_final && !sees_defaults;
        if is_open && self.mode != Mode::Overlap {
            return Projected::Rigid;
        }
        // An item left out is an error, which fits everything, so that no second one is reported.
        let by_default = if item.value.is_none() { self.items.given_by_default_fn(id) } else { None };
        let is_missing = assoc.is_type && item.value.is_none() && !an_impl.is_for_unsized && by_default.is_none();
        let value = item.value.or(by_default.flatten());
        if value.is_none() && !is_missing {
            if self.mode == Mode::Overlap {
                return Projected::Ambiguous;
            }
            self.gap(Gap::ValueNotWorkedOut);
            return Projected::Rigid;
        }
        let mut goals = vec![];
        let Some(mut arguments) = self.confirm_impl(by, goal, p, &mut goals) else {
            return Projected::No;
        };
        let all = self.children_of(assoc_type);
        let (of_trait, own) = all.split_at(self.arguments_of_trait(assoc));
        if !item.is_own {
            arguments = of_trait.to_vec();
        }
        arguments.extend(own);
        if is_open {
            // Another impl may say something else; that this one's conditions fail still counts.
            let value = self.variable(VarKind::Type);
            let never = self.terms.make(Kind::Ambiguous, &[]);
            goals.push(p.with(never));
            return Projected::Is(value, goals);
        }
        let value = match value {
            Some(value) => self.instantiate(value, &arguments),
            None => self.terms.make(Kind::Error, &[]),
        };
        Projected::Is(value, goals)
    }
}

/// A lifetime that a binder outside of a term binds: how far outwards, and which.
#[derive(Clone, Copy, PartialEq, Eq)]
struct BoundOutside {
    outwards: u16,
    i: u16,
}

/// Adds those of a term, each once.
fn bound_outside(terms: &Terms, term: Term, depth: u16, found: &mut Vec<BoundOutside>) {
    let node = terms.node(term);
    if u16::from(node.outer) <= depth {
        return;
    }
    if let Kind::Bound(outwards, i) = node.kind {
        let one = BoundOutside { outwards: outwards - depth, i };
        if !found.contains(&one) {
            found.push(one);
        }
    }
    let inside = depth + u16::from(node.kind.binds());
    for &child in terms.children(term) {
        bound_outside(terms, child, inside, found);
    }
}
