//! Calls: which arguments go where, and what the caller has to do before and after.
use super::*;

impl<'g> Fx<'g> {
    /// The same for a parameter with its type, in a list that ends at `end`.
    #[cold]
    #[inline(never)]
    pub(super) fn param_attrs(&mut self, end: u32) {
        let (q, r) = crate::collect::attrs(self.g, self.p);
        if matches!(self.g.tok(q).kind(), k::RP | k::COMMA) {
            fail(q, "expected something after this attribute");
        }
        if self.g.own(self.p) {
            crate::attr::of_param(self.g, self.p);
        }
        self.p = if !r.cut_out() { q } else { self.g.skip_field(q, end) };
    }

    // ---- calls
    /// May a value of type `t` have no size?
    pub(super) fn sizeless(&mut self, t: Ty) -> bool {
        self.unsized_(t) || self.may_open(t) && self.lacks_size(t)
    }
    /// An error if the program gets to this fn: there is a vector in what goes to or from C for which it does not have
    /// the feature.
    pub(crate) fn c_vectors(&self, l: &[Ty], ret: Ty, tok: u32, call: bool) {
        let g = self.g;
        let near =
            |t: &Ty| mods(*t) == 0 && !t.is_prim() && !t.is_local() && matches!(g.itself(*t), Some(Tk::Struct(_)));
        if g.target.arch != crate::target::Arch::X64
            || !(near(&ret) || l.iter().any(near))
            || self.cur.is_none()
            || g.fns[self.cur.unwrap()].np != 0
            || g.in_lib(self.module)
        {
            return;
        }
        let Some((t, n)) = crate::cabi::lacking(g, l, ret, self.cur.unwrap()) else {
            return;
        };
        let msg = format!(
            "this function {} requires the `{n}` target feature, which is not enabled{}: `{}` is passed \
            in a vector register",
            if call { "call" } else { "definition" },
            if call { " in the caller" } else { "" },
            g.tyname(t)
        );
        let mut e = CompileError::new(tok, msg);
        g.blame(&mut e);
        g.unsure.lock().unwrap().push((CodeRef::of_fn(self.cur.unwrap()), e));
    }
    /// Is this body one of the library, or of another crate, which has been checked? Where the library does in
    /// constants what others may not, it says `rustc_do_not_const_check`.
    pub(super) fn of_lib(&self) -> bool {
        self.module < self.g.root.peek() || self.g.in_core(self.module) || crate::inside()
    }
}
