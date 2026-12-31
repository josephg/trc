//! What code asks of traits, once types are known: which impl a type has a trait by, and what an associated type is. The
//! answers are those of core/traits, which keeps them.
use super::*;
use crate::keys::ProofBits;
use derust_traits::known::{Source, Verdict};
use derust_traits::solve::Choice;


impl G {
    /// `about`: the types that the question names.
    fn asker_of_code(&self, about: Ty) -> Asker<'_, G> {
        // Where opaque types are hidden, nobody looks through those that are named.
        let mode = if shown() || !self.names_opaque_type(about) {
            Mode::Code
        } else {
            Mode::Check
        };
        self.asker_in(mode)
    }
    fn asker_in(&self, mode: Mode) -> Asker<'_, G> {
        let mut asker = Asker::new(self, Rules::Old, mode);
        asker.settings.erased_is_any = true;
        asker
    }
    fn goal_of(&self, tr: TraitId, args: Ty) -> Term {
        let of = Kind::Trait(ids::TraitId(tr.bits()));
        self.terms.make(of, &self.trait_args(tr, &args))
    }
    /// By what the type has the trait, if it does.
    pub fn proof_of(&self, tr: TraitId, args: Ty) -> Sel {
        let mut asker = self.asker_of_code(args);
        let done = asker.try_all(vec![Pending::new(self.goal_of(tr, args), Envs::EMPTY)]);
        let none = Sel { tr, args, im: ProofBits::NONE, iargs: t::UNIT };
        match done.verdict {
            Verdict::Yes => {}
            Verdict::TooDeep => self.too_deep(tr, args),
            Verdict::No | Verdict::Maybe => return none,
        }
        let itself = Sel { im: ProofBits::ITSELF, ..none };
        let Choice::Is(Source::Impl(id)) = done.choice else { return itself };
        match numbers::impl_row(id) {
            ImplRow::OfTrait(im) if !self.is_auto(tr) => {
                let of_impl = self.args_of_impl(im, args, true).expect("the solver has chosen it");
                Sel { im: ProofBits::by(im), iargs: self.intern_tuple(&of_impl), ..none }
            }
            _ => itself,
        }
    }
    /// The arguments with which impl `im` is one for `args`; `NONE` for each that the header does not tell. With
    /// `bounds` these have to hold, and tell the others.
    pub fn args_of_impl(&self, im: TImplId, args: Ty, bounds: bool) -> Option<Vec<Ty>> {
        let row = si::Items::impl_(self, ids::ImplId(im.bits()));
        let mut asker = self.asker_of_code(args);
        let own = asker.fresh(&row.params);
        let head = asker.instantiate(row.head, &own);
        let mut goals = vec![];
        let head = asker.normalize(head, &Pending::new(head, Envs::EMPTY), &mut goals);
        let wanted = self.trait_args(self.timpls[im].tr, &args);
        let goal = asker.terms.make(asker.terms.kind(head), &wanted);
        let goal = asker.normalize(goal, &Pending::new(goal, Envs::EMPTY), &mut goals);
        let p = Pending::new(goal, Envs::EMPTY);
        if !asker.unify_head(head, goal, &p, &mut goals) {
            return None;
        }
        if bounds {
            goals.extend(row.clauses.iter().map(|clause| Pending::new(asker.instantiate(*clause, &own), Envs::EMPTY)));
            if asker.try_all(goals).verdict != Verdict::Yes {
                return None;
            }
        }
        let mut types = crate::door::erased::Eraser::new(self);
        let of = own.iter().zip(&row.params).map(|(own, kind)| {
            if *kind == ParamKind::Lifetime {
                return t::ERASED;
            }
            // A lifetime may stay open: of `B` in `F: FnMut(&mut S) -> Option<B>` nobody says which one it has.
            let own = asker.resolve(*own);
            let own = asker.without_trial(own);
            match types.of(own, &mut |ty| ty) {
                Ok(ty) => ty,
                // Code for it would be wrong.
                // The impl may be one that is wrong, which was told.
                Err(crate::door::erased::NoType::Open) if bounds && self.broken.peek() => CompileError::echo().raise(),
                Err(crate::door::erased::NoType::Open) if bounds => panic!("the bounds of an impl do not tell an argument of it"),
                Err(_) => Ty::NONE,
            }
        });
        Some(of.collect())
    }
    /// What associated type `p` is. `None`: nothing gives it.
    pub fn given_type(&self, p: Ty) -> Option<Ty> {
        let ty = match self.normal_type(self.asker_of_code(p), p)? {
            // Behind an opaque type is a closure of a body that is just being written. Its row is found by that type.
            Err(crate::door::erased::NoType::Closure) => self.known(self.normal_type(self.asker_in(Mode::Check), p)?.ok()?),
            ty => ty.ok()?,
        };
        (ty != p).then_some(ty)
    }
    fn normal_type(&self, mut asker: Asker<'_, G>, p: Ty) -> Option<Result<Ty, crate::door::erased::NoType>> {
        let term = p.term();
        let mut open = vec![];
        let is = asker.normalize(term, &Pending::new(term, Envs::EMPTY), &mut open);
        if asker.went_too_deep() {
            self.too_deep_type(p)
        }
        if !open.is_empty() && asker.try_all(open).verdict != Verdict::Yes {
            return None;
        }
        let is = asker.resolve(is);
        Some(crate::door::erased::Eraser::new(self).of(is, &mut |ty| ty))
    }
    /// `ty` with what the associated types in it are that name a lifetime which it binds itself.
    #[cold]
    pub fn told_in_binder(&self, ty: Ty) -> Ty {
        let mut asker = self.asker_of_code(ty);
        let term = ty.term();
        let is = asker.normalize(term, &Pending::new(term, Envs::EMPTY), &mut vec![]);
        let is = asker.resolve(is);
        crate::door::erased::Eraser::new(self).of(is, &mut |ty| ty).unwrap_or(ty)
    }
    /// Does `args: tr` follow from the bounds `env` on the parameters in it? For messages.
    pub fn follows(&self, tr: Asks, args: Ty, env: &[Bound]) -> bool {
        match tr.as_trait() {
            Some(of) if !env.is_empty() || self.hasp(args) => !self.is_refused(&self.within_bounds(env), self.bound_on(of, args)),
            _ => self.holds(tr, args, 0),
        }
    }
}
