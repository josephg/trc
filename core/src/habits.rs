//! Lints about bodies that rustc warns of without being asked, like those of advice.rs: a `transmute` that a method of
//! the library does as well, a `clone` that only copies a reference, and fns that cannot return without calling
//! themselves.
use super::*;
use crate::{
    lint::{head, l, open},
    X0,
};

/// In place of an operation in `Fx::sures`: `clone` or `deref` was called for a reference to a reference.
pub const DOUBLED: u8 = 241;

impl Fx<'_> {
    /// The name of a field, just read, is one of the struct or union whose `Adt::tok` is `adt`.
    #[cold]
    pub(super) fn saw_field(&mut self, adt: u32) {
        let Some(q) = self.g.given(self.p - 1) else { return };
        if let Some(l) = &mut self.lnt {
            l.fields.push((q, adt));
        }
    }
    /// A union of type `ty` with `n` fields is made by the field `i`.
    #[cold]
    pub(super) fn note_filled(&mut self, ty: Ty, n: u32, i: u32) {
        let Some(a) = self.adt_of(self.sh(ty)).filter(|_| n > 1) else {
            return;
        };
        let a = &self.g.adts[a as usize];
        let name = self.g.fields[(a.fields + i) as usize].name;
        if let Some(l) = &mut self.lnt {
            l.filled.push((name, a.tok));
        }
    }
    /// A `transmute` from `a` to `b`, whose call ends at `end`.
    #[cold]
    pub(super) fn vain_transmute(&self, a: Ty, b: Ty, end: u32) {
        let g = self.g;
        if g.old.making || !g.mine(end) || !g.lint.may_want(l::unnecessary_transmutes) {
            return;
        }
        let bytes = |ty: Ty| mods(ty) == 0 && matches!(g.tys[ty as usize], Tk::Array(t::U8, _));
        let number = |ty: Ty| is_int(ty) || is_float(ty);
        let vain = bytes(a) && number(b)
            || number(a) && bytes(b)
            || is_int(a) && is_int(b) && is_signed(a) != is_signed(b)
            || is_int(a) && is_float(b)
            || is_float(a) && is_int(b)
            || a == t::CHAR && matches!(b, t::U32 | t::I32)
            || matches!(a, t::U32 | t::I32) && b == t::CHAR
            || a == t::BOOL && is_int(b);
        if !vain {
            return;
        }
        let q = if g.tok(end) & 63 == k::RP {
            open(g, end) - 1
        } else {
            end
        };
        let name = if g.tok(q) == k::GT {
            crate::spans::open_angle(g, q) - 2
        } else {
            q
        };
        g.lint
            .note(g, crate::spans::path_start(g, name), l::unnecessary_transmutes, "unnecessary transmute".into());
    }
    /// The method whose name is at `q` was called for a value of type `ty`, and gave a `ret`; the cursor is behind the
    /// call.
    #[cold]
    pub(super) fn advise_double(&mut self, q: u32, ty: Ty, ret: Ty) {
        let g = self.g;
        if q >= X0
            || !matches!(g.name_at(q), Some("clone" | "deref"))
            || !self.listens(q)
            || !g.lint.wants(l::suspicious_double_ref_op)
        {
            return;
        }
        self.sures.push((q, DOUBLED, ty, ret as i64, 0));
        let (from, to) = (self.norm(ty, true), self.norm(ret, true));
        if from == to && mods(from) != 0 && self.der(from).0 == REF {
            self.lnt.as_mut().unwrap().same = (self.p - 1, q);
        }
    }
    /// A method of `self_ty` is called whose name is at `q`, and takes a reference to that. If the value is a reference
    /// that `clone` has only copied, as in `file.clone().write(..)`, rustc sees a reference to a reference there.
    #[cold]
    pub(super) fn advise_copied(&self, q: u32, self_ty: Ty) {
        let (end, name) = self.lnt.as_ref().unwrap().same;
        if end + 2 != q || mods(self.sh(self_ty)) == 0 {
            return;
        }
        self.found_double(name, self.norm(self_ty, true));
    }
    /// The types are known now. What is called for a `&&T` is the method of `&T`: so for one of `T` a `&T` would have
    /// come out, or a `T`.
    pub(super) fn settle_double(&self, q: u32, ty: Ty, ret: Ty) {
        let (ty, ret) = (self.norm(ty, true), self.norm(ret, true));
        if mods(ty) == 0 || ty & LOCAL != 0 {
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
    /// Does every way through this body, which is complete, come to a call of the fn itself? A way that ends otherwise
    /// or goes round and round does not.
    #[cold]
    pub(super) fn endless_calls(&self) {
        let (g, f) = (self.g, self.cur);
        // Of a branch on a constant only one side is there.
        if self.lnt.as_ref().is_some_and(|l| l.folded) {
            return;
        }
        if f == u32::MAX || f < g.base.fns || !g.lint.wants(l::unconditional_recursion) || g.fns[f as usize].body == 0 {
            return;
        }
        let sig = g.fns[f as usize].sig;
        if !g.mine(sig) || !self.b.insts.iter().any(|i| self.calls_itself(i, f)) || self.may_get_by(f) {
            return;
        }
        g.lint
            .note(g, head(g, sig), l::unconditional_recursion, "function cannot return without recursing".into());
    }
    /// Or, for a `Drop::drop`, does it drop a whole value of the type?
    fn calls_itself(&self, i: &Inst, f: u32) -> bool {
        let g = self.g;
        if i.op == op::DROP {
            return i.x & crate::ir::DF_FLAG == 0
                && matches!(g.fns[f as usize].tr, m if m & IMPLF != 0 && g.timpls[(m & !IMPLF) as usize].tr == DROP)
                && self.norm(i.ty, true) == g.fns[f as usize].self_ty;
        }
        if !matches!(i.op, op::CALL | op::CALLG)
            || self.b.extra[i.b as usize] & (crate::ir::CCALL | crate::ir::SIMDC) != 0
        {
            return false;
        }
        if i.a & GENF == 0 {
            return i.a == f;
        }
        let (callee, s, n) = self.b.gcalls[(i.a & !GENF) as usize];
        let args: Vec<Ty> = self.b.gargs[s as usize..(s + n) as usize]
            .iter()
            .map(|t| self.norm(*t, true))
            .collect();
        if args.iter().any(|t| *t == NONE || t & LOCAL != 0) {
            return false;
        }
        let of = |f: u32| g.fns[f as usize].of_trait();
        let Some(tr) = of(callee) else { return callee == f };
        // Within its trait: for the same types.
        if callee == f {
            return (0..g.traits[tr as usize].np).all(|i| args[i as usize] == t::PARAM0 + i as u32);
        }
        // A call of a closure has fewer.
        if args.len() < g.traits[tr as usize].np as usize
            || of(f).is_some()
            || args.iter().any(|t| g.hasp(*t))
            || args.first().is_some_and(|t| g.is_dyn(*t))
        {
            return false;
        }
        guard(|| g.resolved(callee, g.intern_tuple(&args)).0 == f).unwrap_or(false)
    }
    /// Is there a way through the body that calls nothing named `f`?
    fn may_get_by(&self, f: u32) -> bool {
        let insts = &self.b.insts;
        let mut at = vec![usize::MAX; self.b.labels.len()];
        for (i, x) in insts.iter().enumerate() {
            if x.op == op::LABEL {
                at[x.a as usize] = i;
            }
        }
        let place = |l: u32| {
            let mut l = l as usize;
            while self.b.labels[l].alias != 0 && at[l] == usize::MAX {
                l = self.b.labels[l].alias as usize;
            }
            at[l]
        };
        // Of a label: 1 on the way that is looked at, 2 done.
        let mut state = vec![0u8; insts.len()];
        let mut todo = vec![(0usize, false)];
        while let Some((from, left)) = todo.pop() {
            if left {
                state[from] = 2;
                continue;
            }
            if from >= insts.len() {
                return true;
            }
            match state[from] {
                0 => {}
                1 => return true,
                _ => continue,
            }
            state[from] = 1;
            todo.push((from, true));
            let mut i = from;
            loop {
                let Some(x) = insts.get(i) else { return true };
                match x.op {
                    op::RET | op::RETG | op::TRAP | op::YIELD => return true,
                    op::JMP => {
                        todo.push((place(x.a), false));
                        break;
                    }
                    op::BRT | op::BRF => {
                        todo.push((place(x.b), false));
                        todo.push((i + 1, false));
                        break;
                    }
                    op::LABEL if i != from => {
                        todo.push((i, false));
                        break;
                    }
                    _ if self.calls_itself(x, f) => break,
                    _ => i += 1,
                }
            }
        }
        false
    }
}
