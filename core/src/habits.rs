//! Lints about bodies that rustc warns of without being asked, like those of advice.rs: a `transmute` that a method of
//! the library does as well, a `clone` that only copies a reference, and fns that cannot return without calling
//! themselves.
use super::*;
use crate::lint::l;

impl Fx<'_> {
    /// The types are known now. What is called for a `&&T` is the method of `&T`: so for one of `T` a `&T` would have
    /// come out, or a `T`.
    pub(super) fn settle_double(&self, q: u32, ty: Ty, ret: Ty) {
        let (ty, ret) = (self.norm(ty, true), self.norm(ret, true));
        if mods(ty) == 0 || ty.is_local() {
            return;
        }
        let (outer, inner) = self.der(ty);
        if outer != REF || mods(inner) == 0 || self.der(inner).0 != REF || inner != ret {
            return;
        }
        self.found_double(q, ret);
    }
    fn found_double(&self, q: u32, ret: Ty) {
        let g = self.g;
        let (name, instead) = if g.name_at(q) == Some("clone") {
            ("clone", "cloning")
        } else {
            ("deref", "dereferencing")
        };
        g.lint.note(
            g,
            q,
            l::suspicious_double_ref_op,
            format!(
                "using `.{name}()` on a double reference, which returns `{}` instead of {instead} the inner type",
                self.tn(ret)
            ),
        );
    }
}
