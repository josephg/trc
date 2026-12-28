//! Drops and their flags.
use super::*;

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// Drop flags that something may ask for before anything has set them.
    #[inline(never)]
    pub fn flags(&mut self, b: &Ir) {
        for (i, l) in b.locals.iter().enumerate() {
            if l.flags & DFLAG != 0 && l.starts != Starts::UNASKED && !self.home[i].is_nowhere() {
                let r = self.bit(l.starts == Starts::ON);
                self.mem(true, 8, r, Self::SP, self.home[i].in_frame());
            }
        }
    }
    #[inline(never)]
    pub fn set_flags(&mut self, b: &Ir, ins: Inst) {
        let l = if ins.b == 0 {
            std::slice::from_ref(&ins.a)
        } else {
            &b.extra[ins.a as usize..(ins.a + ins.b) as usize]
        };
        let mut r = NONE;
        for &l in l {
            let h = self.home[l as usize];
            if !h.is_nowhere() {
                if r == NONE {
                    r = self.bit(ins.flag_value());
                }
                self.mem(true, 8, r, Self::SP, h.in_frame());
            }
        }
    }
    /// A register with 0 or 1 in it.
    pub fn bit(&mut self, v: bool) -> u32 {
        if !v && Self::HAS_ZR {
            Self::ZR
        } else {
            self.movi(Self::A, v as i64);
            Self::A
        }
    }
    #[inline(never)]
    pub fn drop_value(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let t = res(g, b.ltres, ins.ty);
        if !g.needs_drop(t) || ins.is_of_callee() && g.consumed(t) {
            return self.drop1(b, ins.a);
        }
        let al = if ins.may_be_unaligned() { 0 } else { u8::MAX };
        if let Left::Parts(at_parts) = ins.left() {
            let st = parts_left(b.extra, at_parts);
            if rk(ins.a) == ADDR {
                self.apart(g, b, &st, t, None, self.home[ri(ins.a)].in_frame(), al);
                return self.open(g, b, &st, 0, t, (None, self.home[ri(ins.a)].in_frame()), al);
            }
            // The address has to outlast several calls.
            let (n, off) = self.base(b, ins.a, Self::A);
            self.addi(Self::A, n, off as i64);
            let s = self.slot();
            self.mem(true, KPTR, Self::A, Self::SP, s);
            self.apart(g, b, &st, t, Some(s), 0, al);
            self.open(g, b, &st, 0, t, (Some(s), 0), al);
            self.slots_free.push((s as u32 - self.spill_base) / 8);
            return;
        }
        let skip = match ins.left() {
            Left::IfFlag(flag) => self.if_flag(flag),
            _ => None,
        };
        let (target, o) = g.drop_at(t, al, self.depth + 1);
        let (n, off) = self.base(b, ins.a, Self::arg(0));
        self.addi(Self::arg(0), n, off as i64 + o as i64);
        self.bl_drop(g, t, target);
        if let Some(at) = skip {
            let n = self.code.n as u32;
            self.patch(at, n);
        }
    }
    pub fn bl(&mut self, g: &G, target: CodeRef) {
        self.call_to(g, target);
        self.free |= Self::ARGS;
    }
    /// Calls what drops a value of type `t`.
    pub(super) fn bl_drop(&mut self, g: &G, t: Ty, target: CodeRef) {
        let was = if g.lines {
            let n = self.code.n as u32;
            self.lines.drops(g, n, t)
        } else {
            None
        };
        self.bl(g, target);
        if g.lines {
            let n = self.code.n as u32;
            self.lines.back(n, was);
        }
    }
    /// Skips what follows, up to where the result gets patched to, unless the flag is set.
    pub fn if_flag(&mut self, l: u32) -> Option<usize> {
        Some(self.unless_flag(self.home[l as usize].in_frame()))
    }
    /// Drops what is left of the value of type `t` whose path is `st[q].0`, at `at`: the address in a slot, or the
    /// frame, plus an offset, which is aligned to `al`.
    #[allow(clippy::too_many_arguments)]
    pub fn open(&mut self, g: &G, b: &Ir, st: &[(u32, u32)], q: usize, t: Ty, at: (Option<i32>, i32), al: u8) {
        let own = st[q].1;
        if !g.needs_drop(t) {
            return;
        }
        let kids = b.parts_of(st, q);
        if kids.is_empty() {
            if own == ST_DEAD {
                return;
            }
            let skip = if own != ST_LIVE { self.if_flag(own) } else { None };
            let (target, o) = g.drop_at(t, al, self.depth + 1);
            let n = self.at(at, Self::arg(0));
            self.addi(Self::arg(0), n, at.1 as i64 + o as i64);
            self.next_piece();
            self.bl(g, target);
            if let Some(at) = skip {
                let n = self.code.n as u32;
                self.patch(at, n);
            }
            return;
        }
        if g.is_box(t) {
            // What is left in it, then the memory.
            if own == ST_DEAD {
                return;
            }
            let n = self.at(at, Self::A);
            self.mem(false, KPTR, Self::A, n, at.1 + g.box_ptr(t));
            let s = self.slot();
            self.mem(true, KPTR, Self::A, Self::SP, s);
            self.open(g, b, st, q + 1, g.boxed(t), (Some(s), 0), u8::MAX);
            self.slots_free.push((s as u32 - self.spill_base) / 8);
            let skip = if own != ST_LIVE { self.if_flag(own) } else { None };
            let target = g.own_drop(g.adt(t).unwrap(), t, self.depth + 1);
            let more = g.box_alloc(t).map(|(off, a)| {
                let (f, o) = g.drop_at(a, u8::MAX, self.depth + 1);
                (f, off as i64 + o as i64)
            });
            for (target, off) in [Some((target, 0)), more].into_iter().flatten() {
                let n = self.at(at, Self::arg(0));
                self.addi(Self::arg(0), n, at.1 as i64 + off);
                self.next_piece();
                self.bl(g, target);
            }
            if let Some(at) = skip {
                let n = self.code.n as u32;
                self.patch(at, n);
            }
            return;
        }
        let al = al.min(g.packed_to(t));
        let kid = |i: u32| kids.binary_search_by_key(&i, |x| x.0).ok().map(|k| kids[k].1);
        let l = g.open_fields(t, |i| kid(i).is_some());
        for f in l.chunk_by(|x, y| x.0 == y.0) {
            if own == ST_DEAD && f.iter().all(|x| kid(x.1).is_none()) {
                continue;
            }
            let mut skip = None;
            if let Some(v) = f[0].0 {
                let is = g.is_variant(t, v);
                if is == Is::Never {
                    continue;
                }
                if let Is::In(o, k, ..) | Is::Out(o, k, ..) = is {
                    let n = self.at(at, Self::A);
                    self.tag(k, Self::A, n, at.1 + o as i32);
                }
                skip = self.unless(Self::A, is);
            }
            for &(_, i, ty) in f {
                let at = (at.0, at.1 + g.field_off(t, i) as i32);
                match kid(i) {
                    Some(k) => self.open(g, b, st, k, ty, at, al),
                    None => self.open(g, b, &[(NONE, own)], 0, ty, at, al),
                }
            }
            if let Some(at) = skip {
                let n = self.code.n as u32;
                self.patch(at, n);
            }
        }
    }
}
