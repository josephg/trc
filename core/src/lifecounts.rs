//! How many lifetimes items have as parameters.
use super::*;

impl G {
    /// Is it an `impl Trait` in a result, also in that of a fn of a trait?
    pub fn is_hidden(&self, it: ATyId) -> bool {
        self.opaque(it) || self.atys[it].name == s::IMPL
    }
    /// What the `impl Trait` numbered `it` says that associated types are, as `impl Iterator<Item = T>`.
    pub fn item_types(&self, it: ATyId) -> impl Iterator<Item = (ATyId, Ty)> + '_ {
        let x = &self.atys[it];
        self.bounds
            .slice(x.b0, x.nb as usize)
            .iter()
            .filter(|b| !b.tr.is_trait())
            .map(|b| (b.tr.expect_item(), self.tuple_of(b.args)[1]))
    }
    /// How many lifetimes the associated type `it` has as parameters.
    pub fn own_life_count(&self, it: ATyId) -> u32 {
        let lt = self.own_life_list(it);
        if lt == 0 {
            0
        } else {
            self.lifes_of(lt).len() as u32
        }
    }
    /// How many lifetimes the trait of the associated type `it` has as parameters.
    pub fn trait_life_count(&self, it: ATyId) -> u32 {
        if self.is_hidden(it) {
            return 0;
        }
        self.lifes_of(self.traits[self.trait_of(it)].lt).len() as u32
    }
    /// Where the `<` of its list is, or 0: `AType::gt` tells only of one with types in it.
    pub fn own_life_list(&self, it: ATyId) -> u32 {
        let x = &self.atys[it];
        if self.is_hidden(it) || x.tok == 0 {
            0
        } else {
            super::lifetimes::own_list(self, x.tok)
        }
    }
    pub fn adt_lifes(&self, a: AdtId) -> u32 {
        let lt = self.adts[a].lt;
        if lt == 0 {
            0
        } else {
            self.lifes_of(lt).len() as u32
        }
    }
    /// The arguments of `a` within itself: lifetimes are erased, all others are its parameters.
    pub fn args_within(&self, a: AdtId) -> Vec<Ty> {
        let lifetimes = self.adt_lifes(a);
        (0..self.adts[a].np).map(|n| if n < lifetimes { t::ERASED } else { Ty::param(n) }).collect()
    }
    /// What trait `tr` gets within itself, as a bound has it: `Self`, erased lifetimes, its other parameters.
    pub fn trait_within(&self, tr: TraitId) -> Ty {
        let (count, lifetimes) = (self.traits[tr].np, self.lifes_of(self.traits[tr].lt).len() as u32);
        let of = |n: u32| if (1..=lifetimes).contains(&n) { t::ERASED } else { Ty::param(n) };
        self.on_self(t::PARAM0, &(1..count).map(of).collect::<Vec<_>>())
    }
    /// The type `a` within itself.
    pub fn own_type(&self, a: AdtId) -> Ty {
        self.intern_app(a, &self.args_within(a))
    }
    /// A struct or enum that the compiler knows, which has no parameters but lifetimes.
    pub fn lang_ty(&self, of: La) -> Ty {
        self.own_type(self.lang_adt(of))
    }
}
