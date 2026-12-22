//! `impl Trait`: as the type of an argument a parameter without a name, behind all others of the fn.
use super::*;

/// The name of a parameter that has none.
const NONAME: u32 = u32::MAX;
/// `Fx::impls`: where `impl Trait` may stand.
pub const ARG: u8 = 1;
/// In `Fx::impls`: within another one.
const NEST: u8 = 4;

impl Fx<'_> {
    /// `impl A + B` at `start`.
    #[cold]
    #[inline(never)]
    pub(super) fn impl_ty(&mut self, start: u32) -> Ty {
        let at = self.impls;
        if at == 0 { fail(start, "`impl Trait` is not allowed here"); }
        if at & NEST != 0 { fail(start, "nested `impl Trait` is not allowed"); }
        let n = self.psc.len() as u32;
        if n >= t::NPARAM { fail(start, "too many generic parameters"); }
        let me = t::PARAM0 + n;
        self.psc.push((NONAME, me, 0));
        self.p = start + 1;
        if !matches!(self.t() & 63, k::IDENT | k::KW | k::PATH | k::LP | k::ODD | k::LIFE | k::NTO) { self.err("at least one trait must be specified"); }
        let binds = std::mem::take(&mut self.binds);
        self.impls = at | NEST;
        let mut l = vec![];
        self.bound_list(me, &mut l);
        self.impls = at;
        self.binds = binds;
        if l.is_empty() && self.rlx >> n & 1 == 0 && !self.sized_only(start) { fail(start, "at least one trait must be specified"); }
        self.apb.extend(l);
        me
    }
    /// Only `Sized` and lifetimes, of which nothing is kept?
    fn sized_only(&self, start: u32) -> bool { (start + 1..self.p).any(|q| self.g.tok(q) == tok(k::IDENT, s::SIZED)) }
}
