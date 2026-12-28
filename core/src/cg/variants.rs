//! Which variant a value has.
use super::*;

impl<I> Cg<I>
where
    Cg<I>: Emit,
{
    /// Loads what tells the variant of an enum.
    pub(super) fn tag(&mut self, k: u8, r: u32, n: u32, off: i32) {
        if k & (BOTHW | MIXW) != 0 {
            self.mem(false, KPTR, Self::B, n, off + 8);
        }
        self.mem(false, k & !MIXW, r, n, off);
        if k & BOTHW != 0 {
            self.or(r, Self::B);
        } else if k & MIXW != 0 {
            self.mix(r, Self::B);
        }
    }
    /// Skips what follows unless `r` says so.
    pub(super) fn unless(&mut self, r: u32, is: Is) -> Option<usize> {
        match is {
            Is::In(_, k, v, n) => {
                let c = self.among(k, r, v, n);
                Some(self.skip_if(c ^ 1))
            }
            Is::Out(_, k, v, n) => {
                let c = self.among(k, r, v, n);
                Some(self.skip_if(c))
            }
            _ => None,
        }
    }
    /// `ISVAR`: known for all values, or the condition.
    #[inline(never)]
    pub fn on_variant(&mut self, g: &G, b: &Ir, ins: Inst) -> Result<bool, u32> {
        let is = g.is_variant(res(g, b.ltres, ins.ty), VariantId::at(ins.b));
        let (Is::In(o, k, v, n) | Is::Out(o, k, v, n)) = is else {
            self.drop1(b, ins.a);
            return Ok(is == Is::Always);
        };
        let (r, off) = self.base(b, ins.a, Self::A);
        self.tag(k, Self::A, r, off + o as i32);
        let c = self.among(k, Self::A, v, n);
        Err(if matches!(is, Is::In(..)) { c } else { c ^ 1 })
    }
    /// The `WHEN` at `i` and what depends on it. All that it does between the test and the last choice leaves the flags
    /// alone.
    pub(super) fn when(&mut self, g: &G, b: &Ir, i: usize) -> usize {
        let is = self.test(g, b, b.insts[i].a);
        let mut j = i + 1;
        while let Some(x) = b.insts.get(j).filter(|x| x.is_arm()) {
            let no = x.only_if() == OnlyIf::False;
            let (l, v) = (x.a as usize, b.cval(x.b));
            let home = self.home[l];
            self.cur = j as u32;
            let s = match v {
                Some(0) if Self::HAS_ZR => Self::ZR,
                Some(v) => {
                    self.set_const(Self::B, v);
                    Self::B
                }
                None => self.ireg(b, x.b, Self::B),
            };
            if !home.is_nowhere() && is != Ok(no) {
                let d = match home.get() {
                    Lives::Register(r) if r < 32 => {
                        self.clob(j, r);
                        r
                    }
                    _ => Self::A,
                };
                match is {
                    Ok(_) => self.mov(d, s),
                    Err(cc) => {
                        if d == Self::A {
                            match home.get() {
                                Lives::Frame(at) => self.mem(false, self.kinds[l], d, Self::SP, at),
                                Lives::Register(r) => self.mov(d, r),
                                Lives::Nowhere => {}
                            }
                        }
                        self.pick(d, s, cc ^ no as u32);
                    }
                }
                if d == Self::A {
                    self.to_home(l, self.kinds[l], d);
                }
            }
            j += 1;
        }
        j
    }
    /// `BRT` or `BRF` on an `ISVAR`.
    pub fn branch_variant(&mut self, g: &G, b: &Ir, c: Inst, ins: Inst) {
        let t = ins.op() == op::BRT;
        match self.on_variant(g, b, c) {
            Ok(x) => {
                if x == t {
                    self.jump(b, ins.b);
                }
            }
            Err(cc) => self.jump_if(b, ins.b, cc ^ !t as u32),
        }
    }
    #[inline(never)]
    pub(super) fn variant_op(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let t = res(g, b.ltres, ins.ty);
        match ins.op() {
            op::ISVAR => {
                let c = self.on_variant(g, b, ins);
                let d = self.dst(b, i);
                match c {
                    Ok(x) => self.movi(d, x as i64),
                    Err(cc) => self.set_if(d, cc),
                }
                self.fin(b, i, d);
            }
            op::SETVAR => {
                let Some((o, k, v, wide)) = g.says(t, VariantId::at(ins.b)) else {
                    return self.drop1(b, ins.a);
                };
                let (n, off) = self.base(b, ins.a, Self::B);
                let at = off + ins.offset() as i32 + o as i32;
                // As a `STORE` of this: which of the two it is may depend on what impls there are.
                if self.modes && self.fits(k, v) {
                    self.store_i(k, v, n, None, at);
                } else {
                    self.movi(Self::A, v);
                    self.mem(true, k, Self::A, n, at);
                }
                if let Some(v) = wide {
                    self.movi(Self::A, v);
                    self.mem(true, 11, Self::A, n, off + ins.offset() as i32 + o as i32 + 8);
                }
            }
            _ => {
                if g.no_enum(t) {
                    self.drop1(b, ins.a);
                    let d = self.dst(b, i);
                    self.movi(d, 0);
                    return self.fin(b, i, d);
                }
                let e = g.enc(t);
                if e.one != NONE {
                    self.drop1(b, ins.a);
                    let d = self.dst(b, i);
                    self.movi(d, g.disc(g.adt(t).unwrap().variants.nth(e.one)));
                    return self.fin(b, i, d);
                }
                let (n, off) = self.base(b, ins.a, Self::A);
                self.tag(e.kind, Self::A, n, off + e.off as i32);
                if e.big == NONE {
                    if e.kind & 4 != 0 && e.kind & 3 < 3 {
                        self.sext(Self::A);
                    }
                } else {
                    // Of an enum around a niche, the discriminants are the numbers.
                    let c = self.among(e.kind, Self::A, e.start, e.n);
                    let no = self.skip_if(c ^ 1);
                    if e.n == 1 {
                        self.movi(Self::A, e.from as i64);
                    } else {
                        self.addi(Self::A, Self::A, e.from as i64);
                    }
                    let end = self.skip_always();
                    let n = self.code.n as u32;
                    self.patch(no, n);
                    self.movi(Self::A, e.big as i64);
                    let n = self.code.n as u32;
                    self.patch(end, n);
                }
                let d = self.dst(b, i);
                self.mov(d, Self::A);
                self.fin(b, i, d);
            }
        }
    }
    pub fn at(&mut self, at: (Option<i32>, i32), r: u32) -> u32 {
        match at.0 {
            None => Self::SP,
            Some(s) => {
                self.mem(false, KPTR, r, Self::SP, s);
                r
            }
        }
    }
}
