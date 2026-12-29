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
    /// Calls fn `k` of trait `tr` with the arguments queued from `base` on; `tys`: `Self` and the first parameters of
    /// the trait.
    pub(super) fn call_tr(&mut self, tr: TraitId, k: u32, tys: &[Ty], base: usize, dst: Dst, want: Ty) -> E {
        let f = self.g.traits[tr].f0.nth(k);
        let gv = self.ltl.len() as u32;
        self.ltl.extend(tys);
        self.fresh_more(self.g.fns[f].np as u32 - tys.len() as u32);
        if tys.len() == 1 && self.g.traits[tr].np == 1 && tr != self.lang_tr(La::DEREF) {
            if let Some(f) = self.direct(f, tys[0]) {
                return self.call_end(f, base, dst, 0);
            }
        }
        self.call_end(f, base, dst, gv)
    }
    /// Queues a value.
    pub(super) fn push_val(&mut self, e: E) {
        let e = self.rv(e);
        if self.cls(e.ty()) == Cls::Agg {
            match e.v() {
                M(..) | L(..) => {
                    let e = self.temp(e);
                    if let L(p, _) = e.v() {
                        self.push_mem(p, e.ty());
                    }
                }
                _ => {
                    let d = self.memlocal(e.ty());
                    self.put(d, e);
                    self.push_mem(d.p, e.ty());
                }
            }
        } else {
            self.push_arg(e);
        }
    }

    // ------------------------------------------------------------ ranges

    // ------------------------------------------------------------ `for`, `?`

    // ------------------------------------------------------------ derives
}
