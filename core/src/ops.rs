//! What core defines and the language uses: operators on types they are not built in for, `for` over iterators, `?`,
//! ranges as values, and derived impls. All of it is reached only from where the builtin forms would report an error.
//! Design: docs/design/core.md.
use super::*;

impl<'g> Fx<'g> {
    #[inline]
    pub(super) fn on(&self) -> bool {
        self.g.has_our_core()
    }
    pub(super) fn lang(&self, l: La) -> u32 {
        self.g.lang[l as usize].peek()
    }
    /// The struct or enum that is `l`, where the core is known to have it.
    pub(super) fn lang_adt(&self, l: La) -> AdtId {
        self.g.lang_adt(l)
    }
    /// The trait that is `l`, if the core has it.
    pub(super) fn lang_trait(&self, l: La) -> Option<TraitId> {
        self.g.lang_trait(l)
    }
    /// The same where it does not matter: `COPY` if there is none.
    pub(super) fn lang_tr(&self, l: La) -> TraitId {
        self.g.lang_tr(l)
    }
    /// Is this a type with builtin operators, or not known yet?
    #[inline]
    pub(super) fn prim(&self, t: Ty) -> bool {
        t.is_prim() && t != t::STR && t != t::UNIT || {
            let t = self.sh(t);
            mods(t) == 0
                && (t.is_prim() && t != t::STR && t != t::UNIT
                    || t.is_local()
                        && matches!(self.lt.at(t.local_number() as usize), Lt::Var | Lt::IntVar | Lt::FloatVar))
                || mods(t) == 0 && matches!(self.lk(t), Lt::FnPtr(_, _))
                || mods(t) != 0 && self.der(t).0 > MUTREF
        }
    }

    // ------------------------------------------------------------ ranges

    // ------------------------------------------------------------ `for`, `?`

    // ------------------------------------------------------------ derives
}
