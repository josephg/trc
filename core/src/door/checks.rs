//! Whether declarations are allowed, asked of core/traits. Only a clear no is an error: what the solver can't say yet
//! is accepted.
use super::*;
use derust_traits::known::Verdict;
use derust_traits::overlap::{overlap, Observer, Overlap};

/// What holds within an item: its bounds.
#[derive(Clone, Copy)]
pub struct Within(ids::EnvId);

impl G {
    /// An item with `count` parameters and these bounds. Of the first 64 those in `unsized_` may lack a size.
    pub fn within_bounds(&self, bounds: &[Bound], count: u32, unsized_: u64) -> Within {
        let t = self.answers();
        let kinds = vec![ParamKind::Type; count as usize];
        let mut said = vec![];
        self.clauses(bounds, &kinds, &mut said);
        self.sized_params(&kinds, unsized_, &mut said);
        Within(t.envs.add(&t.terms, self.with_types_resolved(self.elaborated(said))))
    }
    /// An associated type in `ty`, as far as these bounds and the impls tell what it is.
    pub fn settled_within(&self, ty: Ty, within: Within) -> Ty {
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let mut open = vec![];
        let is = asker.normalize(self.term(ty), &Pending::new(self.term(ty), within.0), &mut open);
        let is = asker.resolve(is);
        types::Types::new(self, &[]).of(is, &mut |ty| ty).unwrap_or(ty)
    }
    pub fn within_type(&self, a: AdtId) -> Within {
        self.within_derive(a, &[], &[])
    }
    /// The same for what is derived: all parameters have these traits, and what else is said there holds, too.
    pub fn within_derive(&self, a: AdtId, traits: &[TraitId], more: &[Bound]) -> Within {
        let x = &self.adts[a];
        let mut bounds = self.bounds.slice(x.b0, x.nb as usize).to_vec();
        let of_params = |tr: TraitId| (0..x.np).map(move |n| Bound { tr: tr.into(), args: Ty::param(n) });
        bounds.extend(traits.iter().copied().flat_map(of_params));
        bounds.extend(more);
        self.within_bounds(&bounds, x.np, self.relaxed_type(a))
    }
    pub fn within_impl(&self, i: TImplId) -> Within {
        let im = &self.timpls[i];
        self.within_bounds(self.bounds.slice(im.b0, im.nb as usize), im.np, im.rlx_said())
    }
    /// Is it sure that `args` has the trait not?
    pub fn is_refused(&self, within: Within, tr: TraitId, args: Ty) -> bool {
        let w = &self.answers().terms;
        let goal = w.make(Kind::Trait(ids::TraitId(tr.bits())), &self.trait_args(tr, &args));
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        asker.try_all(vec![Pending::new(goal, within.0)]).verdict == Verdict::No
    }
    /// May two impls of one trait be for the same type?
    pub fn may_overlap(&self, a: TImplId, b: TImplId) -> bool {
        let observer = Observer {
            here: numbers::crate_number(true),
            sees: Some(&self.answers().sees),
            negative_counts: self.feature("with_negative_coherence"),
        };
        let [a, b] = [a, b].map(|id| ids::ImplId(id.bits()));
        overlap(self, observer, a, b, None) == Overlap::May
    }
    /// Is impl `b` for all types that impl `a` is for? Then `a` specializes it, unless that holds the other way, too.
    pub fn is_within_impl(&self, a: TImplId, b: TImplId) -> bool {
        let t = self.answers();
        let [a, b] = [a, b].map(|id| si::Items::impl_(self, ids::ImplId(id.bits())));
        let head = t.terms.children(a.head.erased);
        let mut said = a.clauses.clone();
        if let Kind::Trait(_) = t.terms.kind(a.head.erased) {
            said.push(same(a.head.erased))
        }
        let env = t.envs.add(&t.terms, self.with_types_resolved(self.elaborated(said)));
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let arguments = asker.fresh(&b.params);
        let wider = asker.instantiate(b.head, &arguments);
        let wider = asker.terms.children(wider).to_vec();
        if wider.len() != head.len() || !wider.iter().zip(head).all(|(wider, own)| asker.unify(*wider, *own)) {
            return false;
        }
        let goals = b.clauses.iter().map(|clause| Pending::new(asker.instantiate(*clause, &arguments), env));
        let goals = goals.collect::<Vec<_>>();
        asker.try_all(goals).verdict == Verdict::Yes
    }
}
