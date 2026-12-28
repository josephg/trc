//! Large values, arrays mostly, and the frame: `Box::new([0; 1 << 20])` has its array in a local, passes it on from fn
//! to fn, and copies it to the heap. Each such copy takes time, and room in the frame that a stack may not have.
//! `Inl::one_place` makes one local of those in a row; here is what is constant and needs none.
use super::*;

/// From this size on.
pub const BIG: u32 = 256;

/// The bytes that a local holds, always the same.
#[derive(Clone, Copy)]
enum Same {
    /// A `FILL`: what is at its `extra`, and the type.
    Fill(u32, Ty),
    /// A constant from there on.
    Obj(Ref, u32),
    Else,
}
#[derive(Clone, Copy)]
struct M {
    writes: u32,
    reads: u32,
    leak: bool,
    same: Same,
    /// The instruction that writes it.
    at: u32,
}

impl Inl<'_> {
    /// Is `r` a local that this is about?
    fn large(&mut self, r: Ref) -> bool {
        rk(r) == ADDR && r != NOREF && {
            let x = self.s.locals[ri(r)];
            x.ty != Ty::NONE
                && x.flags & (PAIR | DFLAG) == 0
                && mods(x.ty) == 0
                && !self.g.no_size(x.ty)
                && self.g.layout(x.ty).size >= BIG
                && self.leaves(x.ty).is_none()
        }
    }

    /// A copy of a local that is filled with one value, or is a copy of a constant, and never changes writes that value
    /// where it goes. What nobody reads then is not made.
    #[inline(never)]
    pub(super) fn constants(&mut self, params: &[u32]) {
        let g = self.g;
        let mut ms: Vec<M> = (0..self.s.locals.len() as u32)
            .map(|l| M { writes: 0, reads: 0, leak: !self.large(mk(ADDR, l)), same: Same::Else, at: 0 })
            .collect();
        if ms.iter().all(|m| m.leak) {
            return;
        }
        for &p in params {
            ms[(p & 0x3fff_ffff) as usize].leak = true;
        }
        for n in &self.s.nodes {
            if rk(n.p) == ADDR {
                ms[ri(n.p)].leak = true;
            }
        }
        let none = ms.clone();
        self.writes(&mut ms);
        // What a local that nobody writes is copied to is not written by that.
        let mut any = false;
        for n in 0..self.s.ins.len() {
            let i = self.s.ins[n];
            if i.op() != op::COPY {
                continue;
            }
            let (d, f) = (self.s.extra[i.a as usize], self.s.extra[i.a as usize + 2]);
            if f != NOREF && rk(f) == ADDR && !ms[ri(f)].leak && ms[ri(f)].writes == 0 && d != f {
                any = true;
                if rk(d) == TMP {
                    self.s.to[ri(d)] -= 1;
                } else if rk(d) == ADDR {
                    ms[ri(d)].writes -= 1;
                }
                nop(&mut self.s, n);
            }
        }
        if any {
            ms = none;
            self.writes(&mut ms);
        }
        for m in &mut ms {
            if m.leak || m.writes != 1 {
                m.same = Same::Else;
            }
        }
        for n in 0..self.s.ins.len() {
            let i = self.s.ins[n];
            if i.op() != op::COPY {
                continue;
            }
            let e = i.a as usize;
            let (d, off, f, foff) = (self.s.extra[e], self.s.extra[e + 1], self.s.extra[e + 2], self.s.extra[e + 3]);
            if f == NOREF || rk(f) != ADDR || matches!(ms[ri(f)].same, Same::Else) {
                continue;
            }
            // The parts of a value that is split are written one by one.
            if rk(d) == ADDR
                && (d == f || {
                    let t = self.s.locals[ri(d)].ty;
                    t == Ty::NONE || self.s.locals[ri(d)].flags & PAIR != 0 || self.leaves(t).is_some()
                })
            {
                continue;
            }
            let z = g.layout(i.ty).size;
            let new = match ms[ri(f)].same {
                Same::Fill(x, ty) => {
                    let (v, k, all) = (
                        self.s.extra[x as usize + 2],
                        self.s.extra[x as usize + 3],
                        g.layout(self.s.locals[ri(f)].ty).size,
                    );
                    let (ty, k) = if foff == 0 && z == all {
                        (ty, k)
                    } else if self.cval(v) == Some(0) {
                        (t::U8, z)
                    } else if g.layout(ty).size == 1 {
                        (ty, z)
                    } else {
                        continue;
                    };
                    self.s.extra[e + 2] = v;
                    self.s.extra[e + 3] = k;
                    self.s.ins[n] = Inst { op: op::FILL.into(), x: Mode::NONE, ty, ..i };
                    Same::Fill(e as u32, ty)
                }
                Same::Obj(o, at) => {
                    self.s.extra[e + 2] = o;
                    self.s.extra[e + 3] = at + foff;
                    Same::Obj(o, at + foff)
                }
                Same::Else => continue,
            };
            ms[ri(f)].reads -= 1;
            if rk(d) == ADDR
                && !ms[ri(d)].leak
                && ms[ri(d)].writes == 1
                && off == 0
                && z == g.layout(self.s.locals[ri(d)].ty).size
            {
                ms[ri(d)].same = new;
            }
        }
        for m in &ms {
            if !m.leak && m.writes == 1 && m.reads == 0 && matches!(m.same, Same::Fill(..) | Same::Obj(..)) {
                nop(&mut self.s, m.at as usize);
            }
        }
    }
    /// Who writes and reads those that do not `leak`.
    fn writes(&mut self, ms: &mut [M]) {
        let g = self.g;
        let s = &mut *self.s;
        for (n, i) in s.ins.iter().enumerate() {
            let own = |r: Ref| r != NOREF && rk(r) == ADDR;
            match i.op() {
                op::NOP => {}
                op::LOAD => {
                    if own(i.a) {
                        ms[ri(i.a)].reads += 1;
                    }
                }
                op::STORE => {
                    if own(i.a) {
                        ms[ri(i.a)].writes += 2;
                    }
                    if own(i.b) {
                        ms[ri(i.b)].leak = true;
                    }
                }
                op::COPY | op::FILL => {
                    let e = &s.extra[i.a as usize..];
                    if own(e[0]) {
                        let (m, z) = (&mut ms[ri(e[0])], g.layout(s.locals[ri(e[0])].ty).size);
                        m.writes += 1;
                        m.at = n as u32;
                        m.same = if e[1] != 0 {
                            Same::Else
                        } else if i.op() == op::FILL {
                            if !i.is_from_address()
                                && matches!(rk(e[2]), IMM | crate::ir::BIG)
                                && e[2] != NOREF
                                && g.layout(i.ty).size as u64 * e[3] as u64 == z as u64
                            {
                                Same::Fill(i.a, i.ty)
                            } else {
                                Same::Else
                            }
                        } else if e[2] != NOREF && rk(e[2]) == OBJ && g.layout(i.ty).size == z && {
                            let o = g.ob(ri(e[2]) as usize);
                            o.cst && !o.var
                        } {
                            Same::Obj(e[2], e[3])
                        } else {
                            Same::Else
                        };
                    }
                    if own(e[2]) {
                        if i.op() == op::COPY {
                            ms[ri(e[2])].reads += 1;
                        } else {
                            ms[ri(e[2])].leak = true;
                        }
                    }
                }
                _ => {
                    let mut i = *i;
                    let sret = if matches!(i.op(), op::CALL | op::CALLG) {
                        s.extra[i.b as usize + 1]
                    } else {
                        NOREF
                    };
                    if own(sret) {
                        ms[ri(sret)].writes += 2;
                    }
                    let mut first = own(sret);
                    i.each_ref(&mut s.extra, |r| {
                        if own(*r) {
                            if first && *r == sret {
                                first = false;
                            } else {
                                ms[ri(*r)].leak = true;
                            }
                        }
                    });
                }
            }
        }
    }

    /// `memset` of so much with one value is a `FILL`.
    #[cold]
    #[inline(never)]
    pub(super) fn set_all(&mut self, b: &Ir, w: &Walk, n: usize) -> Option<(Ref, u32)> {
        let g = self.g;
        let i = b.insts[n];
        let x = i.b as usize;
        if i.a & GENF != 0 || b.extra[x] & NARGS != 3 || g.pw != 8 || g.name(g.fns[FnId::at(i.a)].name) != "memset" {
            return None;
        }
        let c = self.at(b, w, b.extra[x + 4]).0;
        let c = self.cval(c).filter(|c| (BIG as i64..1 << 30).contains(c))?;
        let v = self.at(b, w, b.extra[x + 3]).0;
        let v = self.cval(v)?;
        let d = self.at(b, w, b.extra[x + 2]);
        if rk(d.0) == ADDR && !self.large(d.0) {
            return None;
        }
        let v = self.imm(v & 255);
        self.copy(op::FILL, Mode::NONE, t::U8, d, (v, c as u32));
        Some(d)
    }
}
