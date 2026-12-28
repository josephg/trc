//! The code of a body: locals, loads and stores, branches, and where a value lies. What types these have is decided
//! elsewhere.
use super::*;

impl<'g> Fx<'g> {
    /// Notes that `to`, of type `fty`, is part of `of`, of type `ty`, if that is packed or in something packed.
    #[cold]
    #[inline(never)]
    pub(super) fn in_packed(&mut self, of: (Ref, u32), ty: Ty, to: (Ref, u32), fty: Ty) {
        let ty = self.sh(ty);
        let mut al = self.unaligned(ty, of.0, of.1);
        if let Some(a) = self.adt_of(ty) {
            let r = self.g.adts[a].repr;
            if r & crate::attr::PACKED != 0 {
                al = al.min(r & crate::attr::LOG);
            }
        }
        if al != NONE {
            self.unal.push((to.0, to.1, fty, al));
        }
    }
    /// log2 of what the place of type `ty` at `p + o` is aligned to, if it is in something packed.
    #[cold]
    #[inline(never)]
    pub(crate) fn unaligned(&self, ty: Ty, p: Ref, o: u32) -> u32 {
        let ty = self.sh(ty);
        self.unal
            .iter()
            .rev()
            .find(|u| (u.0, u.1) == (p, o) && self.sh(u.2) == ty)
            .map_or(NONE, |u| u.3)
    }
    /// A reference to `e` is to be made.
    #[cold]
    #[inline(never)]
    pub(super) fn aligned(&mut self, e: E) {
        let (L(p, o), ty) = (e.v(), self.sh(e.ty())) else {
            return;
        };
        let al = self.unaligned(ty, p, o);
        if al == NONE {
            return;
        }
        let n = self.norm(ty, false);
        if if self.conc(n) {
            self.g.layout(n).lg as u32 > al
        } else {
            n.is_local() || self.g.needs_lg(n, 0).is_none_or(|l| l > al)
        } {
            self.err("reference to field of packed struct is unaligned");
        }
    }
    /// Type and place of field `fi` (global index) of nominal type `ty` at `p + off`.
    pub(super) fn fplace(&mut self, ty: Ty, p: Ref, off: u32, fi: FieldId) -> (Ty, Ref, u32) {
        let f = &self.g.fields[fi];
        let ty = self.sh(ty);
        if self.pk {
            let r = self.fplace1(ty, p, off, fi);
            self.in_packed((p, off), ty, (r.1, r.2), r.0);
            if self.dr {
                self.note_field((p, off), ty, fi.bits(), r.0, (r.1, r.2));
            }
            return r;
        }
        if self.dr {
            let r = self.fplace1(ty, p, off, fi);
            self.note_field((p, off), ty, fi.bits(), r.0, (r.1, r.2));
            return r;
        }
        if !ty.is_local() && self.g.plain(ty) && !matches!(self.g.itself(ty), Some(Tk::App(..))) {
            return (self.plain_ty(f.ty), p, off + f.off.peek());
        }
        self.fplace1(ty, p, off, fi)
    }
    /// The same in a type with one of `impl Trait` in it, whose layout is not known.
    #[cold]
    pub(super) fn unlaid(&mut self, ty: Ty, p: Ref, off: u32, fi: FieldId) -> (Ty, Ref, u32) {
        let q = self.addr(p, off);
        (self.plain_ty(self.g.fields[fi].ty), self.e1(op::FIELD, ty, q, fi.bits()), 0)
    }
    #[inline]
    pub(crate) fn fplace1(&mut self, ty: Ty, p: Ref, off: u32, fi: FieldId) -> (Ty, Ref, u32) {
        let f = &self.g.fields[fi];
        if !ty.is_local() && self.g.plain(ty) && !matches!(self.g.itself(ty), Some(Tk::App(..))) {
            return (self.plain_ty(f.ty), p, off + f.off.peek());
        }
        if !ty.is_local() && self.g.canon(ty) {
            let q = self.addr(p, off);
            return (self.nz(f.ty), self.e1(op::FIELD, ty, q, fi.bits()), 0);
        }
        if !ty.is_local() && !matches!(self.g.itself(ty), Some(Tk::App(..))) {
            return self.unlaid(ty, p, off, fi);
        }
        let gv = self.app_args(ty);
        let fty = self.inst(f.ty, gv);
        let n = self.norm(ty, false);
        if self.conc(n) {
            return (fty, p, off + self.g.field_off(n, fi.bits()) as u32);
        }
        let q = self.addr(p, off);
        (fty, self.e1(op::FIELD, n, q, fi.bits()), 0)
    }
    #[inline(never)]
    fn cls_ptr(&self, t: Ty) -> Cls {
        if self.is_open_ptr(t) {
            return Cls::Agg;
        }
        if !t.is_local() && self.g.hasj(t) {
            self.note_open(t);
        }
        Cls::Scalar
    }
    pub(super) fn cls(&self, t: Ty) -> Cls {
        let t = self.sh(t);
        if mods(t) != 0 {
            return if self.is_fat(t) {
                Cls::Fat
            } else if self.gener {
                self.cls_ptr(t)
            } else {
                Cls::Scalar
            };
        }
        if t.is_local() {
            return match self.lt.at(t.local_number() as usize) {
                Lt::IntVar | Lt::FloatVar => Cls::Scalar,
                Lt::Var => {
                    if self.opent.get() == 0 {
                        self.opent.set(self.p);
                    }
                    Cls::Agg
                }
                Lt::FnPtr(_, _) => Cls::Scalar,
                _ => Cls::Agg,
            };
        }
        if t.is_prim() {
            return if t <= t::NEVER {
                Cls::Unit
            } else if is_wide(t) {
                Cls::Agg
            } else {
                Cls::Scalar
            };
        }
        match self.g.tys[t] {
            Tk::Enum(_) if self.g.is_cenum(t) => Cls::Scalar,
            Tk::FnPtr(_, _) => Cls::Scalar,
            _ => Cls::Agg,
        }
    }
    pub(crate) fn kind(&self, t: Ty) -> u8 {
        let t = self.sh(t);
        if mods(t) != 0 {
            self.g.pk
        } else if t.is_local() || !self.g.plain(t) {
            0
        } else {
            self.g.layout(t).kind
        }
    }

    // ------------------------------------------------------------ IR building
    #[inline]
    pub fn pos(&self) -> u32 {
        self.b.insts.len() as u32
    }
    pub fn imm(&mut self, v: i64) -> Ref {
        if (-(1 << 28)..1 << 28).contains(&v) {
            mk(IMM, v as u32 & 0x1fff_ffff)
        } else {
            self.b.bigs.push(v);
            mk(BIG, self.b.bigs.len() as u32 - 1)
        }
    }
    pub(super) fn newlocal(&mut self, ty: Ty, flags: u8) -> u32 {
        let l = self.b.locals.len() as u32;
        let p = self.pos();
        self.room.b.locals.push(Local {
            ty,
            start: p,
            end: 0,
            weight: 0,
            call_s: self.room.b.ncalls,
            call_e: self.room.b.ncalls,
            last_mod: 0,
            loopid: 0,
            depth: self.room.loopstack.len() as u8,
            flags,
            starts: Starts::UNASKED,
            gap: [0],
        });
        l
    }
    #[inline]
    pub(super) fn use_local(&mut self, l: usize) {
        let p = self.pos();
        let depth = self.loopstack.len();
        let nc = self.b.ncalls;
        let x = &mut self.room.b.locals[l];
        x.end = p;
        x.call_e = nc;
        x.weight = x.weight.saturating_add(1 << (3 * depth.min(5)));
        if depth > x.depth as usize {
            x.loopid = self.room.loopstack[x.depth as usize];
        }
    }
    /// Registers an operand use at the current position.
    #[inline]
    pub(super) fn u(&mut self, r: Ref) {
        match rk(r) {
            TMP => {
                let i = ri(r) as u32;
                let e = &mut self.b.insts[i as usize];
                e.uses = e.uses.saturating_add(1);
                if e.crosses() {
                    let l = self.cross_local(i);
                    self.use_local(l as usize);
                } else if i < self.block_start || i < self.last_call {
                    self.make_cross(i);
                }
            }
            LOC => self.use_local(ri(r)),
            ADDR => {
                let x = &mut self.b.locals[ri(r)];
                x.flags |= MEM;
                x.end = TO_THE_END;
            }
            _ => {}
        }
    }
    fn cross_local(&self, i: u32) -> u32 {
        let l = self.b.insts[i as usize].crossing_local(i as usize, &self.b.bigcross);
        l.expect("a value that lives in a local")
    }
    /// What is at `p` or behind it has to be found from here if a panic comes up: in the frame or in a register that
    /// calls keep.
    #[cold]
    pub(crate) fn findable(&mut self, p: Ref) -> Option<u32> {
        let l = match rk(p) {
            ADDR => {
                let x = &mut self.b.locals[ri(p)];
                x.flags |= MEM;
                x.end = TO_THE_END;
                return None;
            }
            LOC => ri(p) as u32,
            TMP => {
                let i = ri(p);
                if !self.b.insts[i].crosses() {
                    self.make_cross(i as u32);
                }
                self.b.insts[i].uses = 255;
                self.cross_local(i as u32)
            }
            _ => return None,
        };
        self.stays(l);
        Some(l)
    }
    /// A panic here reads local `l`.
    pub(crate) fn stays(&mut self, l: u32) {
        self.use_local(l as usize);
        self.b.locals[l as usize].call_s = u32::MAX;
    }
    #[cold]
    fn make_cross(&mut self, i: u32) {
        let n = self.b.insts[i as usize];
        let l = self.newlocal(
            if n.ty != Ty::NONE
                && self.g.opt.has(crate::opt::FLOATS)
                && (n.op <= op::SUB
                    || matches!(n.op, op::NEG | op::CAST | op::LOAD | op::FCONST | op::CALL | op::UN | op::BITS))
                && self.is_flo(n.ty)
            {
                n.ty
            } else {
                Ty::NONE
            },
            0,
        );
        let depth = self
            .loopstack
            .iter()
            .take_while(|&&x| self.b.loops[x as usize].start <= i)
            .count();
        let x = &mut self.b.locals[l as usize];
        x.start = i;
        x.call_s = u32::MAX;
        x.depth = depth as u8;
        x.weight = 1 << (3 * depth.min(5));
        self.b.unsorted = true;
        let b = &mut self.room.b;
        b.insts[i as usize].cross(i, l, &mut b.bigcross);
        self.use_local(l as usize);
    }
    /// `st` in the source. Tokens of macros are only there while the body is read, but instances are made later.
    #[inline]
    pub(crate) fn told(&self) -> u32 {
        let st = if self.g.tok(self.st.max(1) - 1).kind() == k::LP && matches!(self.t().kind(), k::RP | k::RB) {
            self.parens(self.st)
        } else {
            self.st
        };
        if st < crate::load::X0 {
            st
        } else {
            self.g.callpos(st)
        }
    }
    /// An expression in parentheses begins with these. This one began at `q`, and its end is before the cursor.
    #[cold]
    #[inline(never)]
    pub(super) fn parens(&self, mut q: u32) -> u32 {
        let g = self.g;
        let mut p = self.p + (self.t().kind() == k::RB) as u32;
        while q > 2
            && g.tok(p).kind() == k::RP
            && g.tok(q - 1).kind() == k::LP
            && q - 1 + g.tok(q - 1).payload() == p
            && self.groups(q - 2)
        {
            q -= 1;
            p += 1;
        }
        q
    }
    /// Is a `(` behind the token at `q` one that only groups?
    pub(super) fn groups(&self, q: u32) -> bool {
        let g = self.g;
        let t = g.tok(q);
        match t.kind() {
            k::IDENT | k::RP | k::RB | k::MACID => false,
            k::KW => !matches!(t.payload(), s::SELF | s::SELFTY | s::SUPER | s::CRATE),
            k::BANG => !matches!(g.tok(q - 1).kind(), k::MACID | k::IDENT),
            // `f::<T>(x)` or `a > (x)`.
            k::GT | k::SHR => {
                let mut open = 0;
                for i in (q.saturating_sub(256).max(1)..=q).rev() {
                    match g.tok(i).kind() {
                        k::GT => open += 1,
                        k::SHR => open += 2,
                        k::LT => open -= 1,
                        k::SHL => open -= 2,
                        _ => continue,
                    }
                    if open <= 0 {
                        return g.tok(i - 1) != k::PATH;
                    }
                }
                true
            }
            _ => t != odd::QUEST,
        }
    }
    /// The code from instruction `i` on, the next one or that before it, comes from the token `q`.
    #[cold]
    #[inline(never)]
    pub(crate) fn line(&mut self, q: u32, i: u32) {
        if let Some(s) = self.g.spot(q) {
            crate::lines::note(&mut self.b.notes.lines, i as usize, s, 0);
        }
    }
    /// The last instruction may panic, with a message of this kind.
    #[inline]
    pub(crate) fn tell(&mut self, kind: u32) {
        if self.g.loud {
            if self.g.lines {
                self.tell_line();
            }
            let i = self.pos() - 1;
            let tok = self.told();
            self.b.at.push(At { i, tok, kind });
        }
    }
    #[cold]
    #[inline(never)]
    fn tell_line(&mut self) {
        let i = self.pos() - 1;
        let st = self.parens(self.st);
        self.line(st, i);
    }
    /// The same for instruction `i`, one of the last.
    pub(crate) fn tell_at(&mut self, i: u32, kind: u32) {
        if self.g.loud {
            let tok = self.told();
            self.tell_place(At { i, tok, kind });
        }
    }
    fn tell_place(&mut self, at: At) {
        let l = &mut self.b.at;
        let n = l.iter().rposition(|a| a.i < at.i).map_or(0, |n| n + 1);
        l.insert(n, at);
    }
    /// The call `i` of a value of type `t` by the trait `by` may lead to a fn with `#[track_caller]`: that sees the
    /// method of the trait, also if this body has a caller to tell of.
    #[cold]
    pub(crate) fn tell_method(&mut self, i: u32, t: Ty, by: CallBy) {
        // What is behind a reference here an instance finds out, see `places::told_place`.
        let tok = self.g.place_of_method(if t.is_local() { t::UNIT } else { t }, by);
        self.tell_place(At { i, tok, kind: pn::MAY | crate::places::HERE });
    }
    #[inline]
    pub(super) fn raw(&mut self, op: u8, x: Mode, ty: Ty, a: u32, b: u32) -> Ref {
        self.b.insts.push(Inst { op, uses: 0, x, ty, a, b });
        if self.unw {
            self.may_unwind(op);
        }
        self.pos() - 1
    }
    #[inline]
    pub(super) fn e1(&mut self, op: u8, ty: Ty, a: Ref, b: u32) -> Ref {
        self.u(a);
        self.raw(op, Mode::NONE, ty, a, b)
    }
    #[inline]
    pub(super) fn e2(&mut self, op: u8, ty: Ty, a: Ref, b: Ref) -> Ref {
        self.u(a);
        self.u(b);
        self.raw(op, Mode::NONE, ty, a, b)
    }
    pub(super) fn set(&mut self, l: u32, v: Ref) {
        if rk(v) == TMP && ri(v) as u32 + 1 == self.pos() && self.b.insts[ri(v)].uses == 0 && Inst::can_go_near(l) {
            let i = &mut self.b.insts[ri(v)];
            if matches!(i.goes(), Goes::Open | Goes::Arg(_) | Goes::Near(_)) && i.op != op::RET2 {
                i.set_goes(Goes::Near(l));
            }
        }
        self.u(v);
        self.use_local(l as usize);
        self.raw(op::SET, Mode::NONE, t::UNIT, l, v);
        self.b.locals[l as usize].last_mod = self.pos();
    }
    /// An operand that was read at position `t0` is about to be consumed: was the variable behind it
    /// changed in between? If so redo the whole function with eager copies (vanishingly rare).
    #[inline]
    pub(super) fn hz(&mut self, r: Ref, t0: u32) {
        if rk(r) == LOC && self.pos() > t0 {
            if self.last_side > t0 {
                self.b.locals[ri(r)].flags |= HELD;
            }
            if self.b.locals[ri(r)].last_mod > t0 {
                self.need_safe = true;
            }
        }
    }
    pub(super) fn hzv(&mut self, v: V, t0: u32) {
        match v {
            S(a) | M(a, _) | L(a, _) | J(a, ..) => self.hz(a, t0),
            F(a, b) => {
                self.hz(a, t0);
                self.hz(b, t0)
            }
            _ => {}
        }
    }
    pub(super) fn load(&mut self, ty: Ty, p: Ref, off: u32) -> Ref {
        self.e1(op::LOAD, ty, p, off)
    }
    pub(super) fn store(&mut self, ty: Ty, p: Ref, off: u32, v: Ref) {
        let (p, off) = if off > Inst::FAR {
            (self.e1(op::PADD, t::UNIT, p, off), 0)
        } else {
            (p, off)
        };
        self.u(p);
        self.u(v);
        self.raw(op::STORE, Mode::at_offset(off), ty, p, v);
        self.last_side = self.pos();
    }
    pub(super) fn copy(&mut self, ty: Ty, dp: Ref, doff: u32, sp: Ref, soff: u32) {
        if dp == sp && doff == soff {
            return;
        }
        self.u(dp);
        self.u(sp);
        let x = self.b.extra.len() as u32;
        self.b.extra.extend([dp, doff, sp, soff]);
        self.raw(op::COPY, Mode::NONE, ty, x, 0);
        self.last_side = self.pos();
    }
    /// The address of a place. Of what a variable points to at offset 0, it is the variable, which may change before
    /// the address is used.
    pub(super) fn addr(&mut self, p: Ref, off: u32) -> Ref {
        if off == 0 && (rk(p) != LOC || !self.safe) {
            p
        } else {
            self.e1(op::PADD, t::UNIT, p, off)
        }
    }
    pub(super) fn label(&mut self) -> u32 {
        self.b.labels.push(Lab { refs: 0, alias: 0 });
        self.b.labels.len() as u32 - 1
    }
    pub(super) fn lref(&mut self, l: u32) {
        if !self.dead {
            self.b.labels[l as usize].refs += 1;
        }
    }
    pub(super) fn bind(&mut self, l: u32) {
        if self.b.labels[l as usize].refs > 0 {
            (self.dead, self.ghost) = (false, false);
            self.raw(op::LABEL, Mode::NONE, t::UNIT, l, 0);
            self.block_start = self.pos();
        } else if self.dead && l == self.never {
            self.dead_branch();
        }
    }
    /// What follows is not reached because a condition is known.
    pub(super) fn dead_branch(&mut self) {
        self.cold = self.pos();
        // A body of the library is the same for all programs: its code may be there already.
        let strict = self.g.strict.peek() && !self.g.in_lib(self.module);
        if self.gener || strict {
            self.raw(op::NOP, Note::DeadBranch.into(), t::UNIT, 0, 0);
            self.b.deadb = true;
            self.ghost = strict;
        }
    }
    pub(super) fn jmp(&mut self, l: u32) {
        self.lref(l);
        self.raw(op::JMP, Mode::NONE, t::UNIT, l, 0);
        self.dead = true;
    }
    pub(super) fn br(&mut self, sense: bool, c: Ref, l: u32) {
        if let Some(v) = self.b.cval(c) {
            if let Some(l) = &mut self.lnt {
                l.folded = true;
            }
            if (v != 0) == sense {
                let live = !self.dead;
                self.jmp(l);
                if live {
                    self.dead_branch();
                }
            } else if self.gener && !self.dead {
                self.never = l;
            }
            return;
        }
        self.lref(l);
        if rk(c) == TMP && ri(c) as u32 + 1 == self.pos() {
            let i = &mut self.b.insts[ri(c)];
            if ((op::EQ..=op::GE).contains(&i.op) || i.op == op::ISVAR) && i.uses == 0 {
                i.set_goes(Goes::Branch);
            }
        }
        self.u(c);
        self.raw(if sense { op::BRT } else { op::BRF }, Mode::NONE, t::UNIT, c, l);
    }
    /// Branch away when the condition is false (resp. true); returns the label to bind there.
    pub(super) fn unless(&mut self, e: E) -> u32 {
        match self.boolv(e) {
            J(c, l) => {
                let (t, f) = self.jl[l as usize];
                let f = if f == 0 { self.label() } else { f };
                self.br(false, c, f);
                if t != 0 {
                    self.bind(t);
                }
                f
            }
            _ => unreachable!(),
        }
    }
    /// A pending bool.
    pub(super) fn pend(&mut self, c: Ref, t: u32, f: u32) -> V {
        if t | f == 0 {
            return J(c, 0);
        }
        self.jl.push((t, f));
        J(c, self.jl.len() as u32 - 1)
    }
    pub(super) fn when(&mut self, e: E) -> u32 {
        match self.boolv(e) {
            J(c, l) => {
                let (t, f) = self.jl[l as usize];
                let t = if t == 0 { self.label() } else { t };
                self.br(true, c, t);
                if f != 0 {
                    self.bind(f);
                }
                t
            }
            _ => unreachable!(),
        }
    }
    /// An operand of `&&` or `||` in a constant.
    pub(super) fn truth(&mut self, e: E) -> E {
        if self.sh(e.ty()) != t::NEVER {
            self.must(t::BOOL, e.ty());
        }
        self.rv(e)
    }
    pub(super) fn boolv(&mut self, e: E) -> V {
        if self.sh(e.ty()) != t::NEVER {
            self.must(t::BOOL, e.ty());
        }
        match self.pre(e).v() {
            S(c) => J(c, 0),
            v @ J(..) => v,
            _ => J(self.imm(0), 0),
        }
    }
    pub(super) fn alias(&mut self, from: u32, to: u32) {
        let r = self.b.labels[from as usize].refs;
        self.b.labels[from as usize].alias = to;
        self.b.labels[to as usize].refs += r;
    }
    pub(super) fn not(&mut self, c: Ref) -> Ref {
        if let Some(v) = self.b.cval(c) {
            return self.imm(1 - v);
        }
        if rk(c) == TMP && ri(c) as u32 + 1 == self.pos() {
            let i = self.b.insts[ri(c)];
            let nan = i.op > op::NE && i.op <= op::GE && (self.is_flo(i.ty) || self.is_var(i.ty));
            let i = &mut self.b.insts[ri(c)];
            if i.uses == 0 && !nan {
                const N: [u8; 6] = [op::NE, op::EQ, op::GE, op::LE, op::GT, op::LT];
                if (op::EQ..=op::GE).contains(&i.op) {
                    i.op = N[(i.op - op::EQ) as usize];
                    return c;
                }
            }
        }
        let one = self.imm(1);
        self.e2(op::XOR, t::BOOL, c, one)
    }

    // ------------------------------------------------------------ values
    /// In `r[i]`, a reference `r` is read after `i` is evaluated (but before the bounds of a range).
    fn lazy_base(&self) -> bool {
        let t = self.t();
        if t.kind() != k::LB {
            return false;
        }
        let (mut q, end) = (self.p + 1, self.p + t.payload());
        while q < end {
            let x = self.g.tok(q);
            match x.kind() {
                k::LP | k::LB | k::LC => q += x.payload(),
                k::DOT2 | k::DOT2EQ => return false,
                _ => {}
            }
            q += 1;
        }
        true
    }
    /// Reads a place; pending bools stay pending.
    #[inline]
    pub(super) fn pre(&mut self, e: E) -> E {
        if self.dr {
            match e.v() {
                L(p, o) => self.moved(p, o, e.ty()),
                Var(l) if self.b.locals[l as usize].flags & MEM != 0 => self.moved(mk(ADDR, l), 0, e.ty()),
                _ => {}
            }
        }
        self.pre0::<true>(e)
    }
    /// The same, whoever uses the value: the place keeps it.
    pub(crate) fn pre0<const MOVE: bool>(&mut self, e: E) -> E {
        let v = match e.v() {
            Var(l) => {
                let mem = self.b.locals[l as usize].flags & MEM != 0;
                match self.cls(e.ty()) {
                    Cls::Fat => {
                        if mem {
                            let a = mk(ADDR, l);
                            F(self.load(t::USIZE, a, 0), self.load(t::USIZE, a, self.g.pw))
                        } else if self.safe && !self.lazy_base() {
                            let z = self.imm(0);
                            F(
                                self.e2(op::WADD, t::USIZE, mk(LOC, l), z),
                                self.e2(op::WADD, t::USIZE, mk(LOC, l + 1), z),
                            )
                        } else {
                            F(mk(LOC, l), mk(LOC, l + 1))
                        }
                    }
                    Cls::Unit => Unit,
                    Cls::Agg if mem => M(mk(ADDR, l), 0),
                    _ => {
                        if mem {
                            S(self.load(e.ty(), mk(ADDR, l), 0))
                        } else if self.safe && !self.lazy_base() {
                            if self.is_flo(e.ty()) {
                                S(self.e1(op::CAST, e.ty(), mk(LOC, l), e.ty().bits()))
                            } else {
                                let z = self.imm(0);
                                S(self.e2(op::OR, e.ty(), mk(LOC, l), z))
                            }
                        } else {
                            S(mk(LOC, l))
                        }
                    }
                }
            }
            M(..) if self.opent.get() == 0 => return e,
            v @ (L(p, off) | M(p, off)) => {
                if MOVE && !self.raws.is_empty() && matches!(v, L(..)) {
                    self.raw_ok(p, e.ty(), false);
                }
                if MOVE && !e.ty().is_prim() && mods(e.ty()) == 0 && !self.dead && matches!(v, L(..)) {
                    self.unowned(p, off, e.ty());
                }
                match self.cls(e.ty()) {
                    Cls::Unit => Unit,
                    Cls::Scalar => S(self.load(e.ty(), p, off)),
                    Cls::Fat => {
                        let a = self.load(if self.incl { e.ty() } else { t::USIZE }, p, off);
                        F(a, self.load(t::USIZE, p, off + self.g.pw))
                    }
                    Cls::Agg => M(p, off),
                }
            }
            _ => return e,
        };
        E::new(e.ty(), v)
    }
    #[inline(never)]
    pub(super) fn rv(&mut self, e: E) -> E {
        let e = self.pre(e);
        debug_assert!(!matches!(e.v(), F(..)) || !self.is_open_ptr(e.ty()));
        match e.v() {
            J(..) => self.rare(e),
            _ => e,
        }
    }
    /// A value made by jumps, for `rv`.
    #[inline(never)]
    pub(super) fn rare(&mut self, e: E) -> E {
        if let J(c, l) = e.v() {
            if l == 0 {
                return E::new(e.ty(), S(c));
            }
            let (t, f) = self.jl[l as usize];
            let r = self.newlocal(t::BOOL, 0);
            let end = self.label();
            if t != 0 {
                let one = self.imm(1);
                if f != 0 {
                    self.br(false, c, f);
                    self.bind(t);
                    self.set(r, one);
                } else {
                    self.set(r, c);
                    self.jmp(end);
                    self.bind(t);
                    self.set(r, one);
                }
            } else {
                self.set(r, c);
            }
            if f != 0 {
                self.jmp(end);
                self.bind(f);
                let z = self.imm(0);
                self.set(r, z);
            }
            self.bind(end);
            return E::new(e.ty(), S(mk(LOC, r)));
        }
        e
    }
    pub(super) fn s(&mut self, e: E) -> Ref {
        match self.rv(e).v() {
            S(r) => r,
            _ if self.dead || self.sh(e.ty()) == t::NEVER => self.imm(0),
            L(p, o) | M(p, o) if self.is_var(e.ty()) => self.load(e.ty(), p, o),
            _ => {
                let m = format!("expected scalar value, found `{}`", self.tn(e.ty()));
                self.err(m)
            }
        }
    }
    /// Writes a value to memory.
    pub(super) fn put(&mut self, d: Dst, e: E) {
        match self.rv(e).v() {
            Unit | Done => {}
            S(r) => self.store(e.ty(), d.p, d.off, r),
            F(a, b) => {
                self.has_size(e); // two words, or the halves of 128 bits

                let (t, n) = if self.g.pw == 4 && self.wide(e.ty()) {
                    (t::U64, 8)
                } else {
                    (t::USIZE, self.g.pw)
                };
                self.store(t, d.p, d.off, a);
                self.store(t, d.p, d.off + n, b)
            }
            M(p, o) | L(p, o) => self.copy(e.ty(), d.p, d.off, p, o),
            _ => unreachable!(),
        }
    }
    /// Two words are a pointer or, not to be moved, a place without a known size.
    pub(super) fn has_size(&self, e: E) {
        let t = self.sh(e.ty());
        if mods(t) == 0 && self.lacking(t) {
            self.no_size(t, self.p.saturating_sub(1));
        }
    }
    pub(super) fn memlocal(&mut self, ty: Ty) -> Dst {
        let l = self.newlocal(ty, MEM);
        Dst { p: mk(ADDR, l), off: 0 }
    }
    pub(super) fn temp(&mut self, e: E) -> E {
        let d = self.memlocal(e.ty());
        self.put(d, e);
        E::new(e.ty(), L(d.p, 0))
    }
    /// Every use of a `const` is a new value, though all read one object: gives places inside it their
    /// own copy before they are changed.
    pub(super) fn own(&mut self, e: E) -> E {
        let (L(mut p, _) | M(mut p, _) | F(mut p, _)) = e.v() else {
            return e;
        };
        if !self.b.shared.is_empty() {
            if let Some(i) = self.shared(p) {
                self.b.shared.swap_remove(i);
                return e;
            }
        }
        let fat = matches!(e.v(), F(..));
        if fat && mods(self.sh(e.ty())) != 0 {
            return e;
        }
        // Is the place behind a pointer that is in the one looked at? Then that does not change itself.
        let mut behind = false;
        loop {
            if rk(p) == LOC && !behind {
                let Some(x) = self.kept.iter().find(|x| x.0 == ri(p) as u32) else {
                    break;
                };
                p = x.1;
                continue;
            }
            if rk(p) != TMP {
                break;
            }
            let i = &self.b.insts[ri(p)];
            match i.op {
                op::ELEM | op::PADD | op::FIELD => p = i.a,
                _ if self.d.through.contains(&p) => (p, behind) = (i.a, true),
                op::ACADDR | op::PICK if behind => return e,
                op::ACADDR | op::PICK => return if fat { self.fat_copy(e, p) } else { self.new_copy(e) },
                op::CALL | op::CALLG if self.on() => {
                    p = self.mutably(ri(p), behind);
                    if p == NOREF {
                        return e;
                    }
                }
                _ => return e,
            }
        }
        if !behind && rk(p) == OBJ && self.g.ob(ri(p)).cst {
            if fat {
                self.fat_copy(e, p)
            } else {
                self.new_copy(e)
            }
        } else {
            e
        }
    }
    /// The slice `e` of what is in the constant at `root`: the same of a copy of all of it.
    #[cold]
    fn fat_copy(&mut self, e: E, root: Ref) -> E {
        let F(p, n) = e.v() else { return e };
        let ty = if rk(root) == OBJ {
            let o = self.g.ob(ri(root));
            let (el, z) = if !o.relocs.is_empty() {
                (t::USIZE, self.g.pw as usize)
            } else if o.align > 8 {
                (t::U128, 16)
            } else if o.bytes.len() % 8 == 0 {
                (t::U64, 8)
            } else {
                (t::U8, 1)
            };
            self.intern(Tk::Array(el, Len::of((o.bytes.len() / z) as u32)))
        } else {
            let i = self.b.insts[ri(root)];
            let a = if i.op == op::PICK { i.a } else { root };
            self.roots.iter().rev().find(|x| x.0 == a).unwrap().1
        };
        let S(q) = ({
            let c = self.new_copy(E::new(ty, L(root, 0)));
            self.addr_of(c)
        }) else {
            unreachable!()
        };
        let d = self.e2(op::WSUB, t::USIZE, p, root);
        let r = self.e2(op::WADD, t::USIZE, q, d);
        E::new(e.ty(), F(r, n))
    }
    /// It may be given a value that needs drop.
    fn new_copy(&mut self, e: E) -> E {
        if self.dr && !self.cmode && self.nd(e.ty()) {
            self.own_temp(e, false)
        } else {
            self.temp(e)
        }
    }
    /// Is the place `p` in one of `Body::shared`?
    #[cold]
    pub(super) fn shared(&self, mut p: Ref) -> Option<usize> {
        while rk(p) == TMP {
            let i = &self.b.insts[ri(p)];
            if !matches!(i.op, op::FIELD | op::PADD | op::ELEM) {
                return None;
            }
            p = i.a;
        }
        if rk(p) == ADDR {
            self.b.shared.iter().position(|x| x.0 == ri(p) as u32)
        } else {
            None
        }
    }
    /// Address of a place, spilling rvalues to a function-long temporary.
    #[inline]
    pub(super) fn addr_of(&mut self, e: E) -> V {
        if !self.raws.is_empty() {
            if let L(p, _) = e.v() {
                self.raw_ok(p, e.ty(), true);
            }
        }
        self.addr_of0(e)
    }
    pub(super) fn addr_of0(&mut self, e: E) -> V {
        match e.v() {
            // Halves of 128 bits are no address of what has a length.
            F(..) if self.wide(e.ty()) => {
                let e = self.wmem(e);
                self.addr_of(e)
            }
            // An async body asks what is there at an `.await`.
            M(..) if self.dr && (self.nd(e.ty()) || self.coro.out != Ty::NONE) => {
                let e = self.own_temp(e, false);
                self.addr_of0(e)
            }
            L(p, o)
                if !self.b.shared.is_empty()
                    && let Some(i) = self.shared(p) =>
            {
                // The same place in the const itself, should nothing in it need drop.
                let (l, q) = self.b.shared[i];
                let (x, l) = (self.addr(p, o), mk(ADDR, l));
                let y = self.e2(op::PICK, t::USIZE, q, l);
                if x == l {
                    return S(y);
                }
                let d = self.e2(op::WSUB, t::USIZE, y, l);
                S(self.e2(op::WADD, t::USIZE, x, d))
            }
            L(p, o) | M(p, o) => S(self.addr(p, o)),
            Var(l) => {
                let p = self.pos();
                let fat = self.cls(e.ty()) == Cls::Fat;
                let x = &mut self.room.b.locals[l as usize];
                if x.flags & MEM == 0 {
                    if x.flags & HELD != 0 && !self.room.loopstack.is_empty() {
                        self.room.need_safe = true;
                    }
                    x.last_mod = p + 1;
                    x.flags |= MEM | (fat as u8) * PAIR;
                    x.end = TO_THE_END;
                    if fat {
                        x.ty = t::USIZE; // else it has room for both, after `let s;`

                        let y = &mut self.b.locals[l as usize + 1];
                        y.last_mod = p + 1;
                        y.flags |= MEM;
                        y.end = TO_THE_END;
                    }
                }
                S(mk(ADDR, l))
            }
            F(a, b) if mods(self.sh(e.ty())) == 0 => {
                if self.wide {
                    self.pack_ref(e)
                } else {
                    F(a, b)
                }
            }
            Unit | Done
                if self.cmode
                    && self.g.tok(self.p - 1).kind() == k::IDENT
                    && self.g.tok(self.p).kind() != k::PATH
                    && matches!(self.g.tok(self.p - 2), k::AND)
                    && self.scope[self.g.tok(self.p - 1).payload() as usize] != 0
                    && !self.of_lib() =>
            {
                let d = self.memlocal(e.ty());
                if let ADDR = rk(d.p) {
                    self.b.locals[ri(d.p)].flags |= NAMED;
                }
                S(d.p)
            }
            Unit | Done => {
                let one = self.sh(e.ty()) == t::UNIT;
                S(self.imm(if one { 1 } else { 8 }))
            }
            _ => {
                let d = self.memlocal(e.ty());
                self.put(d, e);
                S(d.p)
            }
        }
    }

    // ------------------------------------------------------------ operators
    /// Calls routine `r` of the runtime.
    #[cold]
    pub(super) fn rt(&mut self, r: u32, args: &[E], ret: Ty) -> E {
        let base = self.args.len();
        for a in args {
            self.push_arg(*a);
        }
        self.rt_call(r, ret, base)
    }
    pub(super) fn rt_call(&mut self, r: u32, ret: Ty, base: usize) -> E {
        self.room.b.gcalls.push((FRT.nth(r).into(), self.room.b.gargs.len() as u32, 1));
        self.b.gargs.push(t::UNIT);
        self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, ND, 0)
    }
}
