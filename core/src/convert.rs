//! What becomes of a value where another type is wanted: coercions, pointers that get wide, casts, and what is said if
//! it does not fit.
use super::*;

impl<'g> Fx<'g> {
    pub(super) fn never() -> E {
        E::new(t::NEVER, Unit)
    }
    pub(super) fn is_flo(&self, t: Ty) -> bool {
        let t = self.sh(t);
        is_float(t) || t.is_local() && mods(t) == 0 && matches!(self.lt.at(t.local_number() as usize), Lt::FloatVar)
    }
    /// What an earlier reading of the body has found this type to be.
    pub(super) fn found_type(&self, at: LateAt) -> Option<Ty> {
        self.found_types.iter().find(|x| x.0 == at).map(|x| x.1)
    }
    #[cold]
    /// Does a value of type `t` end in a parameter or associated type that may have no size here?
    pub(super) fn lacks_size(&mut self, t: Ty) -> bool {
        let e = self.end_ty(t);
        !self.env_asks_size(e)
    }
    /// `G::lacking`, also of types that are not global.
    pub(crate) fn lacking(&self, t: Ty) -> bool {
        t != Ty::NONE && {
            let t = self.sh(t);
            mods(t) == 0
                && if !t.is_local() {
                    self.g.lacking(t)
                } else {
                    self.unsized_(t) || {
                        let e = self.end_var(t);
                        mods(e) == 0 && !e.is_local() && self.g.lacking(e)
                    }
                }
        }
    }
    /// The operand of `&` is told `[T]` where `&[T]` is expected, but is itself an array.
    pub(crate) fn unsized_(&self, t: Ty) -> bool {
        t != Ty::NONE && {
            let t = self.sh(t);
            mods(t) == 0
                && if !t.is_local() {
                    self.g.no_size(t)
                } else {
                    match self.lt.at(t.local_number() as usize) {
                        Lt::Slice(_) | Lt::Dyn(..) => true,
                        Lt::App(d, ..) if self.g.adts[d].tail != t::UNIT => {
                            let e = self.end_var(t);
                            e == t::STR
                                || e != t::UNIT
                                    && mods(e) == 0
                                    && if !e.is_local() {
                                        self.g.no_size(e)
                                    } else {
                                        matches!(self.lk(e), Lt::Dyn(..))
                                    }
                        }
                        _ => false,
                    }
                }
        }
    }
}
