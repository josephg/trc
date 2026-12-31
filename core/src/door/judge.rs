//! Asks the solver whether what a declaration needs holds within it, and gathers what does not. Only a clear no is an
//! error: what can't be said yet is accepted.
use super::*;
use derust_traits::known::Verdict;

pub struct Judge<'g> {
    pub(super) g: &'g G,
    pub(super) asker: Asker<'g, G>,
    /// The bounds in force, and whose parameters they speak of.
    env: ids::EnvId,
    /// Where nothing is known.
    nothing: ids::EnvId,
    pub(super) kinds: Vec<ParamKind>,
    said: &'g [Scheme],
    pub wrong: Vec<CompileError>,
}

/// Why a goal does not hold.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    No,
    TooDeep,
}

impl<'g> Judge<'g> {
    pub fn new(g: &'g G) -> Self {
        let nothing = g.within_nothing().env();
        Judge {
            g,
            asker: Asker::new(g, Rules::Old, Mode::Check),
            env: nothing,
            nothing,
            kinds: vec![],
            said: &[],
            wrong: vec![],
        }
    }
    /// From here on these bounds hold, for parameters of these kinds.
    pub(super) fn assume(&mut self, kinds: &[ParamKind], said: Vec<Scheme>) {
        self.asker.next_body();
        self.kinds = kinds.to_vec();
        // With what follows from them, which costs no question then.
        let Followed { all, env } = self.g.all_said_by(said);
        (self.said, self.env) = (all, *env);
    }
    /// Looks at one declaration; an error in reading it is one like the others. What can't be read yet says nothing
    /// against the declaration: whoever has to compile it tells of that.
    pub(super) fn look(&mut self, at: u32, f: impl FnOnce(&mut Self)) {
        if let Err(mut error) = guard(|| f(self)) {
            if error.why == Why::NotYet {
                return;
            }
            if error.tok == 0 {
                error.tok = at;
            }
            self.tell(error);
        }
    }
    /// Each place is told of once.
    pub(super) fn tell(&mut self, error: CompileError) {
        if !self.wrong.iter().any(|known| (known.tok, &known.msg) == (error.tok, &error.msg)) {
            self.wrong.push(error);
        }
    }
    fn failure(verdict: Verdict) -> Option<Failure> {
        match verdict {
            Verdict::Yes | Verdict::Maybe => None,
            Verdict::No => Some(Failure::No),
            Verdict::TooDeep => Some(Failure::TooDeep),
        }
    }
    /// Why `goal` does not hold here, if that is sure.
    pub(super) fn fails(&mut self, goal: Term) -> Option<Failure> {
        let is_said = |known: &Scheme| known.erased == goal || known.written == goal;
        if self.said.iter().any(is_said) || self.asker.holds_plainly(goal, self.env) {
            return None;
        }
        Self::failure(self.asker.try_all(vec![Pending::new(goal, self.env)]).verdict)
    }
    /// A bound that speaks of no parameter and never holds.
    pub(super) fn is_vain(&mut self, clause: Term) -> bool {
        let w = &self.g.terms;
        let mut is_closed = !matches!(w.kind(clause), Kind::ForAll(_));
        self.asker.terms.visit(clause, &mut |part| {
            is_closed &= !matches!(w.kind(part), Kind::Param(_) | Kind::Named(_));
            is_closed
        });
        let goal = self.g.as_written(clause).erased;
        is_closed && Self::failure(self.asker.try_all(vec![Pending::new(goal, self.nothing)]).verdict).is_some()
    }
    /// Can `a` and `b` be the same type here?
    pub(super) fn are_same(&mut self, a: Term, b: Term) -> bool {
        if a == b {
            return true;
        }
        let mut open = vec![];
        let mut settled = |judge: &mut Self, ty: Term| {
            let ty = judge.asker.normalize(ty, &Pending::new(ty, judge.env), &mut open);
            judge.asker.resolve(ty)
        };
        let (a, b) = (settled(self, a), settled(self, b));
        self.asker.unify(a, b) && Self::failure(self.asker.try_all(open).verdict).is_none()
    }
    /// May a value of the type `sub` stand where one of `sup` is wanted? A pointer that binds a lifetime may stand for
    /// one that has a certain one there.
    pub(super) fn is_subtype(&mut self, sub: Term, sup: Term) -> bool {
        self.are_same(sub, sup) || {
            let goal = self.asker.terms.make(Kind::Subtype, &[sub, sup]);
            self.fails(goal).is_none()
        }
    }
    /// What must hold for `term` to make sense.
    pub(super) fn needs_of(&mut self, term: Term) -> Vec<Term> {
        if self.g.terms.children(term).is_empty() {
            return vec![];
        }
        self.asker.demands_of_type(term, self.env)
    }
    pub(super) fn demand_formed(&mut self, term: Term, at: u32) {
        self.objects_told(term, at);
        for goal in self.needs_of(term) {
            self.demand(goal, at);
        }
    }
    /// An object says what each associated type of its trait is.
    pub(super) fn objects_told(&mut self, term: Term, at: u32) {
        for object in self.g.objects_in(term) {
            if let Some(error) = self.g.untold_in_object(object, at) {
                self.tell(error)
            }
        }
    }
    /// `goal` must hold; else that is an error at `at`.
    pub(super) fn demand(&mut self, goal: Term, at: u32) {
        if let Some(failure) = self.fails(goal) {
            let error = self.unmet(goal, failure, at);
            self.tell(error);
        }
    }
    /// The error of a goal that fails.
    #[cold]
    pub(super) fn unmet(&mut self, goal: Term, failure: Failure, at: u32) -> CompileError {
        let site = Written::at(at);
        let goal = self.asker.resolve(goal);
        let inside = self.asker.terms.inside_for(goal);
        let kind = self.asker.terms.kind(inside);
        let parts = self.asker.terms.children(inside).to_vec();
        let has_name = |part: &&Term| !self.asker.terms.kind(**part).is_lifetime();
        let names: Vec<String> = parts.iter().filter(has_name).map(|part| self.name_of(*part)).collect();
        match kind {
            _ if failure == Failure::TooDeep => {
                let what = match (kind, &names[..]) {
                    (Kind::Trait(tr), [me, args @ ..]) => self.bound_text(tr, me, args),
                    (_, names) => names.join(" == "),
                };
                CompileError::on(site, format!("overflow evaluating the requirement `{what}`")).with_code(275)
            }
            Kind::Trait(tr) => {
                let (me, args) = names.split_first().expect("a trait has a `Self`");
                self.g.unmet_error(site, TraitId::at(tr.0), me, args)
            }
            // It has no such type because the trait does not hold, which is all that rustc says.
            Kind::Equal
                if let Some(holds) = self.trait_of_item(parts[0])
                    && let Some(failure) = self.fails(holds) =>
            {
                self.unmet(holds, failure, at)
            }
            Kind::ConstHasType => {
                CompileError::on(site, format!("the constant `{}` is not of type `{}`", names[0], names[1]))
            }
            Kind::Equal => {
                CompileError::on(site, format!("type mismatch resolving `{}`", names.join(" == "))).with_code(271)
            }
            Kind::DynCompatible(tr) => {
                let name = self.g.name(self.g.traits[TraitId::at(tr.0)].name);
                CompileError::on(site, format!("the trait `{name}` is not dyn compatible")).with_code(38)
            }
            _ => CompileError::on(site, "mismatched types").with_code(308),
        }
    }
    /// The goal `A: Trait` for `<A as Trait>::Item`.
    fn trait_of_item(&mut self, item: Term) -> Option<Term> {
        matches!(self.asker.terms.kind(item), Kind::Assoc(_)).then(|| self.asker.trait_goal_of(item))
    }
    pub(super) fn bound_text(&self, tr: ids::TraitId, me: &str, args: &[String]) -> String {
        format!("{me}: {}{}", self.g.name(self.g.traits[TraitId::at(tr.0)].name), crate::wording::listed(args))
    }
    /// A type as messages have it.
    #[cold]
    pub(super) fn name_of(&self, term: Term) -> String {
        match crate::door::erased::Eraser::new(self.g).of(term, &mut |ty| ty) {
            Ok(ty) => self.g.tyname(ty),
            Err(_) => self.asker.terms.show(term, &|item| si::Items::name(self.g, item)),
        }
    }
}
