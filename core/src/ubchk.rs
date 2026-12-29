//! Checks that builds for debugging have, as those of rustc
//! (`compiler/rustc_mir_transform/src/check_{alignment,null,enums}.rs`): is a raw pointer that is read, written or
//! borrowed through null or not aligned, and does `transmute` give a value that the enum has? Not in the library, and
//! nothing for code without raw pointers and `transmute`. A check that fails ends the program: `pn::NULL` and what
//! follows it.
use super::*;
use crate::{
    ir::un,
    places::pn,
    pre::{CHECKED, NOCHK},
};
use derust_lower::Tags;

impl Fx<'_> {
    /// The checks of a fn of another crate, as in rustc: those for raw pointers are where that crate has them, and
    /// those for overflow too; but if it is generic or `#[inline]`, this one has to have them as well. Returns the bits
    /// of `Body::lib`.
    #[cold]
    #[inline(never)]
    pub(super) fn checks(&mut self, fun: &Func) -> u8 {
        let g = self.g;
        if self.theirs.0 != Some(fun.module) {
            let r = g.crate_of(fun.module);
            let has = |n: &str| g.crates.iter().any(|c| c.root == r && c.has(n));
            self.theirs = (Some(fun.module), has("overflow_checks"), has("ub_checks"));
        }
        self.ub = self.theirs.2;
        if !self.theirs.1 {
            if self.unmarked(fun.sig) {
                NOCHK
            } else {
                0
            }
        } else if fun.np != 0 || !g.opt.has(crate::opt::WRAP) || self.inline(fun.sig) {
            0
        } else {
            CHECKED
        }
    }
    /// The same for a fn of a library of a project, whose crates have different checks for overflow: the crate itself
    /// reads it, for all others.
    #[cold]
    #[inline(never)]
    pub(super) fn checks_for_others(&mut self, fun: &Func) -> u8 {
        let has_checks = !self.g.opt.has(crate::opt::WRAP);
        if !has_checks {
            if self.unmarked(fun.sig) {
                NOCHK
            } else {
                0
            }
        } else if fun.np != 0 || self.inline(fun.sig) {
            0
        } else {
            CHECKED
        }
    }
    fn inline(&self, sig: u32) -> bool {
        let Some(n) = self.g.syms.find("inline") else {
            return false;
        };
        let (g, mut q) = (self.g, sig - 1);
        // The first one counts.
        let mut r = false;
        loop {
            q -= 1;
            let t = g.tok(q);
            match t.kind() {
                k::SEMI | k::LC | k::RC => return r,
                k::IDENT if t.payload() == n => {
                    r = g.tok(q + 1).kind() != k::LP || g.name(g.tok(q + 2).payload()) != "never"
                }
                _ => {}
            }
        }
    }
    /// `e` is `*p`, with `p` a raw pointer: only what is done with that place says whether, and what, there is to
    /// check.
    #[cold]
    #[inline(never)]
    pub(super) fn note_raw(&mut self, e: E, mut tk: u32) -> E {
        let V::L(mut p, 0) = e.v() else { return e };
        if self.cmode || self.unsized_(e.ty()) {
            return e;
        }
        // Where the whole place begins: `(*p).x`.
        while self.g.tok(tk - 1).kind() == k::LP
            && !matches!(self.g.tok(tk - 2).kind(), k::IDENT | k::RP | k::RB | k::GT)
        {
            tk -= 1;
        }
        let old = self.raws.iter().rposition(|x| x.0 == p);
        // What is not only in raw pointers, as the address of a variable or a reference, and what is one of another
        // type too, gets a name for this place alone.
        let own = match rk(p) {
            TMP | IMM | BIG => false,
            LOC => {
                let t = self.sh(self.b.locals[ri(p)].ty);
                mods(t) == 0 || self.der(t).0 <= MUTREF
            }
            _ => true,
        };
        if own || old.is_some_and(|i| self.raws[i].1 != e.ty()) {
            p = self.e1(op::PADD, t::UNIT, p, 0);
        } else if let Some(i) = old {
            self.raws[i].2 = tk;
            return e;
        }
        // Places are used soon.
        if self.raws.len() == 64 {
            self.raws.drain(..32);
        }
        self.raws.push((p, e.ty(), tk));
        E::new(e.ty(), V::L(p, 0))
    }
    /// The place at `p`, of type `ty`, is borrowed, or read or written: is it behind a raw pointer, and that a good
    /// one?
    #[cold]
    #[inline(never)]
    pub(super) fn raw_ok(&mut self, mut p: Ref, ty: Ty, borrow: bool) {
        let (of, tk) = loop {
            if let Some(x) = self.raws.iter().rev().find(|x| x.0 == p) {
                break (x.1, x.2);
            }
            if rk(p) != TMP {
                return;
            }
            let i = &self.b.insts[ri(p)];
            if !matches!(i.op(), op::FIELD | op::PADD | op::ELEM) {
                return;
            }
            p = i.a;
        };
        while rk(p) == TMP {
            let i = &self.b.insts[ri(p)];
            if i.op() != op::PADD || i.b != 0 {
                break;
            }
            p = i.a;
        }
        if self.dead || self.cmode {
            return;
        }
        let ty = self.sh(if borrow { ty } else { of });
        if self.unsized_(ty) || self.sh(of) == t::NEVER {
            return;
        }
        let g = self.g;
        // `&*p`, `&mut *p`
        let amp = tk - 1 - (g.tok(tk - 1) == kw(s::MUT)) as u32;
        let st = std::mem::replace(
            &mut self.room.st,
            if !borrow {
                tk
            } else if self.room.fmt != 0 {
                self.room.fmt
            } else if g.tok(amp) == k::AND {
                amp
            } else {
                tk
            },
        );
        self.good(p, ty, borrow);
        self.st = st;
    }
    fn good(&mut self, p: Ref, ty: Ty, borrow: bool) {
        let g = self.g;
        let known = self.conc(ty);
        let (al, none) = if known {
            (g.about(intr::ALIGN as u32, ty) as u32, !borrow && g.about(0, ty) == 0)
        } else {
            (0, false)
        };
        // The same pointer again: it is what it was, unless it is a variable that has been set since, or what was
        // between is not always run.
        if al != 0 && !none {
            let now = self.pos();
            self.room.good.retain(|x| x.2 <= now && x.2 >= self.room.block_start);
            if self
                .good
                .iter()
                .any(|x| x.0 == p && x.1 >= al && (rk(p) != LOC || self.b.locals[ri(p)].last_mod <= x.2))
            {
                return;
            }
            if self.good.len() == 8 {
                self.good.remove(0);
            }
        }
        if al == 1 {
            if !none {
                self.nonnull(p, if borrow { pn::NULLREF } else { pn::NULL });
            }
        } else {
            // Is it a multiple? The low bits come to the top, where they make it too large, as 1 less makes null.
            // Nothing of a value without a size is read, so null is good for that.
            let (u, all) = if g.pw == 8 {
                (t::U64, -1)
            } else {
                (t::U32, u32::MAX as i64)
            };
            let (n, max) = if known {
                let n = al.trailing_zeros();
                (self.imm(n as i64), self.imm((all as u64 >> n) as i64))
            } else {
                let a = self.raw(op::SIZEOF, Mode::NONE, ty, intr::ALIGN as u32, 0);
                let (n, z) = (self.e1(op::UN, u, a, un::CTZ), self.imm(0));
                let m = self.e2(op::WSUB, u, z, a);
                (n, self.e2(op::ROR, u, m, n))
            };
            let one = self.imm(1);
            let mut x = if known {
                self.ror(u, p, n)
            } else {
                self.e2(op::ROR, u, p, n)
            };
            if none {
                x = self.bin(op::OR, u, x, one);
            } else if !known && !borrow {
                let (n, z) = (self.raw(op::SIZEOF, Mode::NONE, ty, 0, 0), self.imm(0));
                let no = self.bin(op::EQ, t::USIZE, n, z);
                x = self.e2(op::OR, u, x, no);
            }
            let x = self.bin(op::WSUB, u, x, one);
            // Which of the two it is tells the message what null is.
            if borrow {
                self.chk(op::CHKIDX, x, max, pn::ALIGN);
            } else {
                let max = self.bin(op::WSUB, u, max, one);
                self.chk(op::CHKLE, x, max, pn::ALIGN);
            }
        }
        if al != 0 && !none {
            let now = self.pos();
            self.good.push((p, al, now));
        }
    }
    fn nonnull(&mut self, x: Ref, kind: u32) {
        let z = self.imm(0);
        match self.b.cval(x) {
            Some(0) => self.chk(op::CHKIDX, z, z, kind),
            Some(_) => {}
            None => {
                self.e2(op::CHKNE, t::USIZE, x, z);
                self.tell(kind);
            }
        }
    }
    /// What tells the variants of the enum `to`, if it can be told here, when a value of type `from` becomes one.
    pub(super) fn valid_tags(&self, from: Ty, to: Ty) -> Tags {
        let g = self.g;
        if !self.conc(to) || mods(to) != 0 || self.adt_of(to).is_none_or(|a| !g.adts[a].is_enum()) {
            return Tags::Any;
        }
        let lx = g.lx(to);
        if lx.un {
            // Another check tells of a value that nobody can have.
            let is_told = self.conc(from) && g.lx(from).un;
            return if is_told { Tags::Any } else { Tags::None };
        }
        let enc = lx.enc;
        if enc.one != NONE || enc.kind & MIXW != 0 || g.layout(to).size == 0 {
            return Tags::Any;
        }
        let lg = enc.kind & 3;
        // The runs of values that it may have.
        let all = u64::MAX >> (64 - (8 << lg));
        let runs: Vec<(u64, u64)> = if enc.big == NONE {
            let a = &g.adts[self.adt_of(to).unwrap()];
            let mut l: Vec<u64> = a.variants.run(a.nvariants).map(|v| g.disc(v) as u64 & all).collect();
            l.sort_unstable();
            let mut r: Vec<(u64, u64)> = vec![];
            for v in l {
                match r.last_mut() {
                    Some(x) if x.1.wrapping_add(1) == v => x.1 = v,
                    _ => r.push((v, v)),
                }
            }
            if r.len() > 1 && r[0].0 == 0 && r[r.len() - 1].1 == all {
                r[0].0 = r.pop().unwrap().0;
            }
            r
        } else {
            match lx.niche {
                Some(n) if n.off == enc.off && n.lg == lg as u32 => vec![(n.lo, n.hi)],
                _ => return Tags::Any,
            }
        };
        if runs.iter().any(|r| r.1.wrapping_sub(r.0) & all == all) {
            return Tags::Any;
        }
        Tags::Runs { at: enc.off, kind: lg, runs }
    }
    /// `e`, or if that says nothing what is at `d`, comes from a `transmute` with the type arguments `gv`: if it is an
    /// enum, is it of one of its variants?
    #[cold]
    #[inline(never)]
    pub(super) fn enum_ok(&mut self, e: E, d: Dst, gv: u32) -> E {
        let g = self.g;
        let (from, to) = (self.sh(self.ltl[gv as usize]), self.sh(self.ltl[gv as usize + 1]));
        if self.cmode {
            self.never_read(to);
        }
        if !self.ub || self.cmode || self.kctx || self.dead {
            return e;
        }
        let (at, lg, runs) = match self.valid_tags(from, to) {
            Tags::Any => return e,
            Tags::None => {
                let z = self.imm(0);
                self.chk(op::CHKIDX, z, z, pn::ENUM);
                return e;
            }
            Tags::Runs { at, kind, runs } => (at, kind, runs),
        };
        let u = t::U8.nth(lg as u32);
        let (e, x) = match e.v() {
            V::S(v) if g.layout(to).size == 1 << lg => (e, self.retype(v, to, u)),
            V::S(_) => {
                let e = self.temp(e);
                let V::L(p, o) = e.v() else { return e };
                (e, self.load(u, p, o + at))
            }
            V::L(p, o) | V::M(p, o) => (e, self.load(u, p, o + at)),
            V::Done if d.p != NOREF => (e, self.load(u, d.p, d.off + at)),
            _ => return e,
        };
        let mut c = NOREF;
        for (lo, hi) in runs {
            let (l, n) = (self.imm(wrap(lo as i64, lg)), self.imm(wrap(hi.wrapping_sub(lo) as i64, lg)));
            let y = if lo == 0 { x } else { self.bin(op::WSUB, u, x, l) };
            let is = self.bin(op::LE, u, y, n);
            c = if c == NOREF {
                is
            } else {
                self.bin(op::OR, t::BOOL, c, is)
            };
        }
        if self.b.cval(c) == Some(1) {
            return e;
        }
        let ok = self.label();
        if self.b.cval(c).is_none() {
            self.br(true, c, ok);
        }
        let x = if lg == 3 { x } else { self.retype(x, u, t::U64) };
        self.e2(op::CHKNE, t::U64, x, x);
        self.tell(pn::ENUM);
        self.bind(ok);
        e
    }
}
