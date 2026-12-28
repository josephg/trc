//! Glue: code that drops, clones or marks values of a type.
use super::*;

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// The code that drops a value of type `t`: its own `drop`, then its fields.
    pub(super) fn make_glue(&mut self, g: &G, t: Ty) {
        let [me, x, _] = Self::KEEP;
        let start = self.code.n as u32;
        if g.lines {
            self.lines.glue(g, start);
        }
        self.unw.note(start, Self::glue_word(2, 0));
        self.glue_enter(2);
        self.mov(me, Self::arg(0));
        self.rows.clear();
        self.steps.clear();
        let (rows, own) = (g.unwind, Seat { r: me, off: vec![0] });
        if let Some(Tk::Array(e, n)) = g.itself(t) {
            let (target, o) = g.drop_target(e, self.depth + 1);
            self.movi(x, g.count(n) as i64);
            if rows {
                let s = self.step(
                    Do::Rest(Seat { r: x, off: vec![0] }, g.layout(e).size, target),
                    own.at(o as i32),
                    None,
                    vec![],
                    NONE,
                );
                self.row(s);
            }
            let top = self.code.n as u32;
            self.addi(Self::arg(0), me, o as i64);
            self.bl_drop(g, e, target);
            self.addi(me, me, g.layout(e).size as i64);
            self.count_down(x, top);
            self.glue_leave(2);
            self.ret();
            if rows {
                self.wrote(g, kind::ROWS, start);
            }
            return;
        }
        let (l, al) = (g.drop_fields(t), g.packed_to(t));
        // The steps for these fields, the first of them on top.
        let due = |s: &mut Self, f: &[(Option<VariantId>, u32, Ty)], only: &Only, up: u32| {
            f.iter().rev().fold(up, |up, x| {
                let (target, o) = g.drop_at(x.2, al, s.depth + 1);
                s.step(Do::Drop(target), own.at(g.field_off(t, x.1) as i32 + o as i32), None, only.clone(), up)
            })
        };
        if let Some(a) = g.adt(t).filter(|a| a.drop.is_some()) {
            if rows {
                let mut up = NONE;
                for f in l.chunk_by(|x, y| x.0 == y.0) {
                    if let Some(only) = Self::variant(g, t, f[0].0, &own, &vec![]) {
                        up = due(self, f, &only, up);
                    }
                }
                self.row(up);
            }
            let f = g.own_drop(a, t, self.depth + 1);
            self.bl(g, f);
            self.row(NONE);
        }
        let fields = |s: &mut Self, f: &[(Option<VariantId>, u32, Ty)]| {
            // While field `i` is dropped, those behind it are due: `after[i]`, one chain for all of them.
            let mut after = vec![NONE; if rows { f.len() } else { 0 }];
            for i in (1..after.len()).rev() {
                after[i - 1] = due(s, &f[i..i + 1], &vec![], after[i]);
            }
            for (i, x) in f.iter().enumerate() {
                if rows {
                    s.row(after[i]);
                }
                let (target, o) = g.drop_at(x.2, al, s.depth + 1);
                s.addi(Self::arg(0), me, g.field_off(t, x.1) as i64 + o as i64);
                if i + 1 < f.len() {
                    s.bl_drop(g, x.2, target);
                } else {
                    s.glue_leave(2);
                    s.tail(target);
                }
            }
        };
        if l.is_empty() || l[0].0.is_some() {
            if !l.is_empty() {
                let e = g.enc(t);
                if e.one == NONE {
                    self.tag(e.kind, x, me, e.off as i32);
                }
            }
            for f in l.chunk_by(|x, y| x.0 == y.0) {
                let is = g.is_variant(t, f[0].0.unwrap());
                if is == Is::Never {
                    continue;
                }
                let at = self.unless(x, is);
                fields(self, f);
                if let Some(at) = at {
                    let n = self.code.n as u32;
                    self.patch(at, n);
                }
            }
            self.glue_leave(2);
            self.ret();
        } else {
            fields(self, &l);
        }
        if rows {
            self.wrote(g, kind::ROWS, start);
        }
    }
    pub(super) fn make_moved(&mut self, g: &G, t: Ty) {
        let l = g.layout(t);
        let z = up(l.size as u64, 4) as i64;
        if g.lines {
            let n = self.code.n as u32;
            self.lines.glue(g, n);
        }
        self.unw.note(self.code.n as u32, Self::glue_word(2, z as u32));
        self.glue_enter(2);
        self.addi(Self::SP, Self::SP, -z);
        self.copy(Self::SP, 0, Self::arg(0), 0, l.size);
        let (target, o) = g.drop_target(t, self.depth + 1);
        self.addi(Self::arg(0), Self::SP, o as i64);
        self.bl_drop(g, t, target);
        self.addi(Self::SP, Self::SP, z);
        self.glue_leave(2);
        self.ret();
    }
    /// The code of `clone` for a type that does not define it itself: the bits, then what the fields do.
    pub(super) fn make_clone_glue(&mut self, g: &G, t: Ty) {
        let [me, to, x] = Self::KEEP;
        let from = Self::arg(0);
        let a = g.inner(t);
        if g.flat(t) {
            let (l, t) = (g.layout(t), a);
            let l = Layout { kind: g.layout(t).kind, ..l };
            if g.is_fat(t) {
                self.mem(false, KPTR, Self::R1, from, 8);
                self.mem(false, KPTR, Self::R0, from, 0);
            } else if l.kind != 0 {
                self.mem(false, l.kind, Self::R0, from, 0);
            } else if !g.is_unit(t) {
                self.mov(Self::A, Self::SRET);
                self.copy(Self::A, 0, from, 0, l.size);
            }
            self.ret();
            return;
        }
        let start = self.code.n as u32;
        let al = g.packed_to(t);
        // A field that is not aligned enough is copied. The room for that is there from the beginning: the frame has
        // one size.
        let copy = |t: Ty| {
            if g.layout(t).lg > al {
                up(g.layout(t).size as u64, 4) as i64
            } else {
                0
            }
        };
        let room = if al == u8::MAX {
            0
        } else if let Some(Tk::Array(e, _)) = g.itself(t) {
            copy(e)
        } else {
            g.clone_fields(t).iter().map(|f| copy(f.2)).max().unwrap_or(0)
        };
        // What travels in registers is made in the frame.
        let regs = a != t && !g.by_addr(a);
        let below = room + regs as i64 * 16;
        self.unw.note(start, Self::glue_word(3, below as u32));
        self.glue_enter(3);
        self.rows.clear();
        self.steps.clear();
        if below != 0 {
            self.addi(Self::SP, Self::SP, -below);
        }
        if regs {
            self.mov(me, from);
            self.addi(to, Self::SP, room);
        } else {
            self.mov(me, from);
            self.mov(to, Self::SRET);
        }
        let one = |s: &mut Self, t: Ty, o: i64| {
            let args = g.intern_tuple(&[t]);
            let target = s.callee(g, FCLONE.into(), args);
            if copy(t) != 0 {
                s.copy(Self::SP, 0, me, o as i32, g.layout(t).size);
                s.addi(from, Self::SP, 0);
            } else {
                s.addi(from, me, o);
            }
            s.addi(Self::SRET, to, o);
            s.bl(g, target);
            let t = g.inner(t);
            let k = g.layout(t).kind;
            if k != 0 {
                s.addi(Self::R1, to, o);
                s.mem(true, k, Self::R0, Self::R1, 0);
            } else if mods(t) != 0 {
                s.addi(Self::B, to, o);
                s.mem(true, KPTR, Self::R0, Self::B, 0);
                s.mem(true, KPTR, Self::R1, Self::B, 8);
            }
        };
        if let Some(Tk::Array(e, n)) = g.itself(t) {
            self.movi(x, g.count(n) as i64);
            if g.unwind && g.needs_drop(e) {
                let (f, o) = g.drop_target(e, self.depth + 1);
                let s = self.step(
                    Do::Made(Seat { r: x, off: vec![0] }, g.layout(e).size, g.count(n) as u32, f),
                    Seat { r: to, off: vec![o as i32] },
                    None,
                    vec![],
                    NONE,
                );
                self.row(s);
            }
            let top = self.code.n as u32;
            one(self, e, 0);
            for r in [me, to] {
                self.addi(r, r, g.layout(e).size as i64);
            }
            self.count_down(x, top);
        } else {
            self.copy(to, 0, me, 0, g.layout(t).size);
            for f in g.clone_fields(t).chunk_by(|x, y| x.0 == y.0) {
                let mut skip = None;
                if let Some(v) = f[0].0 {
                    let is = g.is_variant(t, v);
                    if is == Is::Never {
                        continue;
                    }
                    if let Is::In(o, k, ..) | Is::Out(o, k, ..) = is {
                        self.tag(k, Self::A, me, o as i32);
                    }
                    skip = self.unless(Self::A, is);
                }
                let mut up = NONE;
                for x in f {
                    if g.unwind {
                        self.row(up);
                    }
                    one(self, x.2, g.field_off(t, x.1) as i64);
                    if g.unwind && g.needs_drop(x.2) {
                        let (f, o) = g.drop_at(x.2, al, self.depth + 1);
                        up = self.step(
                            Do::Drop(f),
                            Seat { r: to, off: vec![g.field_off(t, x.1) as i32 + o as i32] },
                            None,
                            vec![],
                            up,
                        );
                    }
                }
                if let Some(at) = skip {
                    let n = self.code.n as u32;
                    self.patch(at, n);
                }
            }
        }
        if regs {
            let k = g.layout(a).kind;
            if k != 0 {
                self.mem(false, k, Self::R0, Self::SP, room as i32);
            } else if mods(a) != 0 {
                self.mem(false, KPTR, Self::R0, Self::SP, room as i32);
                self.mem(false, KPTR, Self::R1, Self::SP, room as i32 + 8);
            }
        }
        if below != 0 {
            self.addi(Self::SP, Self::SP, below);
        }
        self.glue_leave(3);
        self.ret();
        if g.unwind {
            self.wrote(g, kind::ROWS, start);
        }
    }
}
