//! arm64: how the walker's steps in `cg.rs` are encoded.
use crate::{
    cg::*,
    glob::*,
    ir::*,
    memory::Stretch,
    opt::{magic, smagic},
    places::*,
};

pub struct Arm64;
const ZR: u32 = 31;
const SP: u32 = 31;
const FP: u32 = 29;
pub const X8: u32 = 8; // address scratch; also the sret register at calls
pub const A: u32 = 16; // operand scratch
pub const B: u32 = 17;

#[inline]
fn rrr(op: u32, d: u32, n: u32, m: u32) -> u32 {
    op | d | n << 5 | m << 16
}
#[inline]
fn sf(k: u8) -> u32 {
    if k & 3 == 3 {
        1 << 31
    } else {
        0
    }
}
/// The type field of an instruction for floats.
#[inline]
fn fty(k: u8) -> u32 {
    ((k & 1) as u32) << 22
}
const EQ: u32 = 0;
const NE: u32 = 1;
const HS: u32 = 2;
const LO: u32 = 3;
const VS: u32 = 6;
const HI: u32 = 8;
const LS: u32 = 9;
const GE: u32 = 10;
const LT: u32 = 11;
const GT: u32 = 12;
const LE: u32 = 13;
/// N:immr:imms for a logical immediate, if encodable.
pub fn logimm(v: u64, is64: bool) -> Option<u32> {
    let v = if is64 {
        v
    } else {
        let x = v & 0xffff_ffff;
        x | x << 32
    };
    if v == 0 || v == !0 {
        return None;
    }
    let mut size = 64;
    while size > 2 {
        let h = size / 2;
        let m = (1u64 << h) - 1;
        if v & m != v >> h & m {
            break;
        }
        size = h;
    }
    let mask = if size == 64 { !0 } else { (1u64 << size) - 1 };
    let e = v & mask;
    let ones = e.count_ones();
    let rot = if e & 1 == 0 {
        e.trailing_zeros()
    } else {
        let lead = (!(e | !mask)).leading_zeros() - (64 - size);
        (size - lead) % size
    };
    let un = if rot == 0 {
        e
    } else {
        (e >> rot | e << (size - rot)) & mask
    };
    if un != if ones == 64 { !0 } else { (1u64 << ones) - 1 } {
        return None;
    }
    let immr = (size - rot) % size;
    let imms = (!(size * 2 - 1) & 0x3f) | (ones - 1);
    Some((((size == 64) as u32) << 12 | immr << 6 | imms) << 10)
}

impl Cg<Arm64> {
    #[inline(always)]
    fn w(&mut self, x: u32) {
        self.code.w(x)
    }
    /// The address `x` in a register, for instructions without an offset.
    fn plain_at(&mut self, b: &Ir, x: Ref) -> u32 {
        let (n, off) = self.base(b, x, A);
        if off == 0 {
            return n;
        }
        self.addi(A, n, off as i64);
        A
    }
    fn trap_if(&mut self, cc: u32) {
        self.cold_at(self.code.n as u32);
        self.w(0x54000000 | cc);
    }
    fn cmp(&mut self, b: &Ir, k: u8, x: Ref, y: Ref) {
        let n = self.reg(b, x, A);
        if let Some(v) = b.cval(y) {
            if (0..4096).contains(&v) {
                return self.w(0x7100001f | sf(k) | n << 5 | (v as u32) << 10);
            }
            if (-4095..0).contains(&v) {
                return self.w(0x3100001f | sf(k) | n << 5 | ((-v) as u32) << 10);
            }
        }
        let m = self.reg(b, y, B);
        self.w(rrr(0x6b00001f | sf(k), 0, n, m));
    }
    fn cc(op_: Op, k: u8) -> u32 {
        let s = k & 4 != 0;
        match op_ {
            op::EQ => EQ,
            op::NE => NE,
            op::LT => {
                if s {
                    LT
                } else {
                    LO
                }
            }
            op::GT => {
                if s {
                    GT
                } else {
                    HI
                }
            }
            op::LE => {
                if s {
                    LE
                } else {
                    LS
                }
            }
            _ => {
                if s {
                    GE
                } else {
                    HS
                }
            }
        }
    }
    /// Re-normalises a w-register value to kind `k` (8/16 bit).
    fn ext(&mut self, d: u32, n: u32, k: u8) {
        let bits = (8 << (k & 3)) - 1;
        self.w(if k & 4 != 0 { 0x13000000 } else { 0x53000000 } | d | n << 5 | bits << 10);
    }
    fn sp(&mut self, op: u32) {
        if self.frame < 4096 {
            self.w(op | SP | SP << 5 | self.frame << 10);
        } else {
            self.sp_by(op, self.frame.div_ceil(4096));
        }
    }
    /// Moves the stack pointer by pages of 4 KB: `op` is `sub` or `add`.
    fn sp_by(&mut self, op: u32, mut pages: u32) {
        while pages != 0 {
            let n = pages.min(4095);
            self.w(op | 1 << 22 | SP | SP << 5 | n << 10);
            pages -= n;
        }
    }
    /// Makes room for the locals. Every page of 16 KB is touched on the way down, so that a large frame does not jump
    /// over the page that guards the end of the stack.
    fn sp_down(&mut self) {
        // What `enter` takes for the alignment comes on top.
        let more = if self.over() {
            let al = 1 << (31 - self.aligns.leading_zeros());
            if al < 1 << 14 {
                0
            } else {
                al
            }
        } else {
            0
        };
        if self.frame + more < 1 << 14 {
            return self.sp(0xd1000000);
        }
        let f = self.room() + more;
        self.movi(A, f as i64);
        // sub x16, sp, x16. Then: sub sp, sp, #4, lsl #12; str xzr, [sp]; sub x17, sp, x16; cmp x17, #4, lsl #12; b.hs
        // back. Last: mov sp, x16
        for w in [0xcb3063f0, 0xd14013ff, 0xf90003ff, 0xcb3063f1, 0xf140123f, 0x54ffff82, 0x9100021f] {
            self.w(w);
        }
        self.sp_by(0x91000000, more >> 12);
    }
    /// Bytes for the saved registers.
    fn save(&self) -> u32 {
        let n = self.pairs().count_ones();
        if self.leaf && n == 0 {
            0
        } else {
            16 + n * 16
        }
    }
    /// Between or into vector registers.
    #[cold]
    fn vmov(&mut self, d: u32, s: u32) {
        self.w(match (d > 31, s > 31) {
            (true, true) => 0x1e604000,
            (true, _) => 0x9e670000,
            _ => 0x9e660000,
        } | d & 31
            | (s & 31) << 5);
    }
    #[cold]
    fn vmovi(&mut self, r: u32, v: i64) {
        // The constants that `fmov` has: 1 sign, 3 exponent and 4 fraction bits.
        let f = |v: u64, e: u32, m: u32| {
            let x = v >> (m - 4) & 0xff;
            let top = v >> (m + 2) & ((1 << (e - 2)) - 1);
            (v & ((1 << (m - 4)) - 1) == 0 && (top == 1 << (e - 3) || top == (1 << (e - 3)) - 1))
                .then_some((x & 0x7f | (v >> (e + m) & 1) << 7) as u32)
        };
        if v != 0 && v >> 32 == 0 {
            if let Some(i) = f(v as u64, 8, 23) {
                return self.w(0x1e201000 | i << 13 | r & 31);
            }
        } else if v != 0 {
            if let Some(i) = f(v as u64, 11, 52) {
                return self.w(0x1e601000 | i << 13 | r & 31);
            }
        }
        let s = if v == 0 {
            ZR
        } else {
            self.movi(A, v);
            A
        };
        self.vmov(r, s);
    }
    fn fcmp(&mut self, b: &Ir, k: u8, x: Ref, y: Ref) {
        let n = self.freg(b, x, Self::FA) & 31;
        if b.cval(y) == Some(0) {
            return self.w(0x1e202008 | fty(k) | n << 5);
        }
        let m = self.freg(b, y, Self::FB) & 31;
        self.w(rrr(0x1e202000 | fty(k), 0, n, m));
    }
    /// Steps whose operands or result are floats of kind `k`.
    #[inline(never)]
    fn fvalue(&mut self, b: &Ir, i: usize, k: u8) {
        let ins = b.insts[i];
        if ins.op() == op::FCONST {
            let v = b.cval(if k == KF32 { ins.b } else { ins.a }).unwrap();
            let d = self.fdst(b, i);
            self.movi(d, v);
            return self.ffin(b, i, d);
        }
        if ins.op().is_comparison() {
            self.fcmp(b, k, ins.a, ins.b);
            let d = self.dst(b, i);
            self.w(0x1a9f07e0 | d | (Self::fcc(ins.op()) ^ 1) << 12);
            return self.fin(b, i, d);
        }
        if ins.op() == op::BITS {
            let n = self.ireg(b, ins.a, A);
            let d = self.fdst(b, i);
            self.w(if k == KF32 { 0x1e270000 } else { 0x9e670000 } | n << 5 | d & 31);
            return self.ffin(b, i, d);
        }
        let n = self.freg(b, ins.a, Self::FA) & 31;
        let w = match ins.op() {
            op::UN => {
                [0x1e21c000, 0x1e20c000, 0x1e254000, 0x1e24c000, 0x1e25c000, 0x1e244000, 0x1e264000]
                    [(ins.b - un::SQRT) as usize]
                    | n << 5
            }
            op::NEG => 0x1e214000 | n << 5,
            o => {
                let m = self.freg(b, ins.b, Self::FB) & 31;
                rrr(
                    match o {
                        op::ADD => 0x1e202800,
                        op::SUB => 0x1e203800,
                        op::MUL => 0x1e200800,
                        op::DIV => 0x1e201800,
                        _ => unreachable!("op {o:?} of floats"),
                    },
                    0,
                    n,
                    m,
                )
            }
        };
        let d = self.fdst(b, i);
        self.w(w | fty(k) | d & 31);
        self.ffin(b, i, d);
    }
    #[inline(never)]
    fn fcast(&mut self, b: &Ir, i: usize, from: u8, to: u8) {
        let x = b.insts[i].a;
        if from & FL == 0 {
            let n = self.ireg(b, x, A);
            let d = self.fdst(b, i);
            self.w(if from & 4 != 0 { 0x1e220000 } else { 0x1e230000 } | sf(from) | fty(to) | n << 5 | d & 31);
            return self.ffin(b, i, d);
        }
        let n = self.freg(b, x, Self::FA);
        if to & FL != 0 {
            let d = self.fdst(b, i);
            if from == to {
                self.mov(d, n);
            } else {
                self.w(if to == KF32 { 0x1e624000 } else { 0x1e22c000 } | (n & 31) << 5 | d & 31);
            }
            return self.ffin(b, i, d);
        }
        let (d, sg) = (self.dst(b, i), to & 4 != 0);
        // fcvtzs, fcvtzu: these saturate, and give 0 for NaN
        self.w(if sg { 0x1e380000 } else { 0x1e390000 } | sf(to) | fty(from) | (n & 31) << 5 | d);
        if to & 3 < 2 {
            let bits = 8 << (to & 3);
            if sg {
                self.movi(X8, (1 << (bits - 1)) - 1);
                self.w(rrr(0x6b00001f, 0, d, X8));
                self.w(rrr(0x1a800000 | GT << 12, d, X8, d));
                self.w(0x2a2003e0 | X8 | X8 << 16);
                self.w(rrr(0x6b00001f, 0, d, X8));
                self.w(rrr(0x1a800000 | LT << 12, d, X8, d));
            } else {
                self.movi(X8, (1 << bits) - 1);
                self.w(rrr(0x6b00001f, 0, d, X8));
                self.w(rrr(0x1a800000 | HI << 12, d, X8, d));
            }
        }
        self.fin(b, i, d);
    }
    /// The condition after `fcmp`; its opposite holds for NaN where it does not.
    fn fcc(o: Op) -> u32 {
        match o {
            op::EQ => EQ,
            op::NE => NE,
            op::LT => 4,
            op::GT => GT,
            op::LE => LS,
            _ => GE,
        }
    }
    fn to_label(&mut self, b: &Ir, l: u32, word: u32) {
        let l = Self::label(b, l);
        self.fix.push((self.code.n as u32, l));
        self.w(word);
        if self.labpos[l as usize] != u32::MAX {
            self.back(l);
        }
    }
    /// The saved registers, in pairs as compact unwind info has them: bit 2 * i for x19 + 2 * i, from bit 10 on for
    /// those of d8 to d15.
    fn pairs(&self) -> u32 {
        let (r, f) = (self.saved as u32 >> 19, (self.saved >> 40) as u32 & 255);
        (r | r >> 1) & 0x155 | ((f | f >> 1) & 0x55) << 10
    }
    /// `stp` (or `ldp`: bit 22) of the pair `i`, the first of which goes above the other. `at`: 0 at `off`, 1 << 23 the
    /// same and moves the stack pointer there, 3 << 22 the other way.
    fn pair(&mut self, i: u32, how: u32, off: i32) {
        let (r, op) = if i < 10 {
            (19 + i, 0x2900_0000 | 1 << 31)
        } else {
            (i - 2, 0x2d00_0000 | 1 << 30)
        };
        self.w((op ^ how) | (r + 1) | r << 10 | SP << 5 | ((off / 8) as u32 & 127) << 15);
    }
    /// Before a leaf calls the panic routine: a frame like those of others, in the room that `enter` has left or below.
    #[cold]
    fn stand(&mut self) {
        self.stubs = true;
        let f = self.room();
        if f == 0 {
            self.w(0xa9bf7bfd);
            return self.w(0x910003fd);
        }
        if f <= 504 {
            self.w(0xa9007bfd | (f - 16) / 8 << 15);
            return self.w(0x910003fd | (f - 16) << 10);
        }
        if f < 4096 {
            self.w(0xf90003fd | (f - 16) / 8 << 10);
            self.w(0xf90003fe | (f - 8) / 8 << 10);
            return self.w(0x910003fd | (f - 16) << 10);
        }
        self.sp_by(0x91000000, f >> 12);
        self.w(0xa9bf7bfd);
        self.w(0x910003fd);
        self.sp_by(0xd1000000, f >> 12);
        self.w(0x910043ff);
    }
    /// Bytes for locals; a leaf has 16 more on top, where the stubs of its checks put x29 and x30.
    fn room(&self) -> u32 {
        if self.frame < 4096 {
            self.frame
        } else {
            (self.frame + 4095) & !4095
        }
    }
}
/// `d` = `n` rotated right by the constant `v`, of which only the low bits count; `s` is the bit for 64 bits.
fn ror(s: u32, d: u32, n: u32, v: i64) -> u32 {
    0x13800000 | s | s >> 9 | n << 16 | (v as u32 & if s != 0 { 63 } else { 31 }) << 10 | n << 5 | d
}
#[test]
fn rotations() {
    assert_eq!(ror(0, 1, 2, 8), 0x1382_2041); // ror w1, w2, #8
    assert_eq!(ror(1 << 31, 1, 2, 40), 0x93c2_a041); // ror x1, x2, #40
    assert_eq!(
        (ror(0, 1, 2, 40), ror(1 << 31, 1, 2, 104), ror(0, 1, 2, -24)),
        (ror(0, 1, 2, 8), ror(1 << 31, 1, 2, 40), ror(0, 1, 2, 8))
    );
}
impl Cg<Arm64> {
    /// Divides by the constant `v`, without a division if it can, in x8, x16 and x17.
    fn div_by(&mut self, b: &Ir, i: usize, k: u8, v: i64) -> bool {
        let (ins, bits, sg) = (b.insts[i], 8u32 << (k & 3), k & 4 != 0);
        let (rem, d) = (
            ins.op() == op::REM,
            if sg {
                v.unsigned_abs()
            } else {
                v as u64 & u64::MAX >> (64 - bits)
            },
        );
        if d < 2 {
            return false;
        }
        let (small, n) = (bits < 64, if sg { bits.max(32) } else { bits });
        let lsr = |d: u32, n: u32, s: u32| 0xd340fc00 | s << 16 | n << 5 | d;
        let m = if d.is_power_of_two() {
            if !sg {
                return false;
            }
            None
        } else if sg {
            let (m, s) = smagic(d, n);
            Some((m as u128, s))
        } else {
            let m = magic(d, n);
            if m.is_none() {
                return false;
            }
            m
        };
        let mut x = self.reg(b, ins.a, A);
        if sg && small {
            self.w(0x93407c00 | A | x << 5);
            x = A;
        } // sxtw
        match m {
            None => {
                let p = d.trailing_zeros();
                self.w(0x9340fc00 | 63 << 16 | x << 5 | X8);
                self.w(0x8b400000 | X8 | x << 5 | X8 << 16 | (64 - p) << 10);
                self.w(0x9340fc00 | p << 16 | X8 << 5 | X8);
            }
            Some((m, s)) => {
                let low = (m & ((1 << n) - 1)) as u64;
                self.movi(X8, low as i64);
                if small {
                    self.w(rrr(if sg { 0x9b007c00 } else { 0x9ba07c00 }, X8, x, X8));
                } else {
                    self.w(rrr(if sg { 0x9b407c00 } else { 0x9bc07c00 }, X8, x, X8));
                }
                // As a signed factor it is less by 2^64.
                if sg && !small && low >> 63 != 0 {
                    self.w(rrr(0x8b000000, X8, X8, x));
                }
                if m >> n != 0 {
                    // (x - h) / 2 + h, since the sum of x and h may have a bit too many.
                    if small {
                        self.w(lsr(X8, X8, n));
                    }
                    self.w(rrr(0xcb000000, B, x, X8));
                    self.w(0x8b400000 | X8 | X8 << 5 | B << 16 | 1 << 10);
                    if s > 1 {
                        self.w(lsr(X8, X8, s - 1));
                    }
                } else {
                    let s = if small { n + s } else { s };
                    if s != 0 {
                        self.w(if sg {
                            0x9340fc00 | s << 16 | X8 << 5 | X8
                        } else {
                            lsr(X8, X8, s)
                        });
                    }
                }
                if sg {
                    self.w(0x8b400000 | X8 | X8 << 5 | X8 << 16 | 63 << 10);
                }
            }
        }
        let s = if small { 0 } else { 1 << 31 };
        if rem {
            if m.is_none() {
                let d = d.trailing_zeros();
                let r = self.dst(b, i);
                self.w(0x4b000000 | s | r | x << 5 | X8 << 16 | d << 10);
                return {
                    self.fin(b, i, r);
                    true
                };
            }
            self.movi(B, d as i64);
            let d = self.dst(b, i);
            self.w(0x1b008000 | s | d | X8 << 5 | B << 16 | x << 10);
            self.fin(b, i, d);
        } else {
            let d = self.dst(b, i);
            self.w(if sg && v < 0 { 0x4b0003e0 } else { 0x2a0003e0 } | s | d | X8 << 16);
            self.fin(b, i, d);
        }
        true
    }
}
impl Emit for Cg<Arm64> {
    fn link(
        g: &G,
        cgs: &[Self],
        _: &[crate::link::Batch],
        fnpos: &crate::util::VArr<crate::link::FnPlace, FnId>,
        o: crate::link::Order,
        threads: usize,
    ) -> Stretch {
        crate::macho::link(g, cgs, fnpos, o, threads)
    }
    const EXTRA: u64 = 0;
    const LAST: u64 = 0;
    const TEMPS: u64 = 0b1111 << 9; // x9-x12
    const ARGS: u64 = 0xff;
    const NARG: usize = 8;
    const LEAF: u64 = 0xff;
    const LOCALS: u64 = 0b111 << 13; // x13-x15
    const CALLEE: u64 = 0x3ff << 19; // x19-x28
    const FA: u32 = 34;
    const FB: u32 = 35;
    const FTEMPS: u64 = 0xf << 36;
    const FLOCALS: u64 = 0xffff << 48;
    const FCALLEE: u64 = 0xff << 40; // v0 and v1 are for `copy` and `fill`
    const HAS_ZR: bool = true;
    const ZR: u32 = ZR;
    const SP: u32 = SP;
    const A: u32 = A;
    const B: u32 = B;
    const SRET: u32 = X8;
    const R0: u32 = 0;
    const R1: u32 = 1;
    const KEEP: [u32; 3] = [19, 20, 21];
    #[inline(always)]
    fn arg(i: usize) -> u32 {
        i as u32
    }
    #[inline(always)]
    fn temps(&self) -> u64 {
        Self::TEMPS
    }
    fn movi(&mut self, r: u32, v: i64) {
        if r > 31 {
            return self.vmovi(r, v);
        }
        let u = v as u64;
        if u < 0x10000 {
            return self.w(0xd2800000 | r | (u as u32) << 5);
        }
        if !u < 0x10000 {
            return self.w(0x92800000 | r | (!u as u32) << 5);
        }
        if u >> 32 == 0 && !(u as u32) < 0x10000 {
            return self.w(0x12800000 | r | !(u as u32) << 5);
        }
        if let Some(e) = logimm(u, true) {
            return self.w(0xb2000000 | r | ZR << 5 | e);
        }
        let neg = (0..4).filter(|i| u >> (16 * i) & 0xffff == 0xffff).count()
            > (0..4).filter(|i| u >> (16 * i) & 0xffff == 0).count();
        let skip = if neg { 0xffff } else { 0 };
        let mut first = true;
        for i in 0..4u32 {
            let h = (u >> (16 * i)) as u32 & 0xffff;
            if h == skip {
                continue;
            }
            if first {
                first = false;
                if neg {
                    self.w(0x92800000 | r | (h ^ 0xffff) << 5 | i << 21);
                } else {
                    self.w(0xd2800000 | r | h << 5 | i << 21);
                }
            } else {
                self.w(0xf2800000 | r | h << 5 | i << 21);
            }
        }
    }
    #[inline]
    fn mov(&mut self, d: u32, s: u32) {
        if d != s {
            if (d | s) > 31 {
                return self.vmov(d, s);
            }
            self.w(0xaa0003e0 | d | s << 16);
        }
    }
    fn or(&mut self, d: u32, s: u32) {
        self.w(0xaa000000 | d | d << 5 | s << 16);
    }
    fn mix(&mut self, d: u32, s: u32) {
        self.w(0xca000000 | d | d << 5 | s << 16);
        self.w(ror(1 << 31, s, s, 7));
        for n in [0, 12] {
            self.w(0xca400000 | d | d << 5 | n << 10 | s << 16);
        }
    }
    /// d = n + imm (n may be SP).
    fn addi(&mut self, d: u32, n: u32, v: i64) {
        let (op, a) = if v < 0 {
            (0xd1000000, v.unsigned_abs())
        } else {
            (0x91000000u32, v as u64)
        };
        if a == 0 {
            if n != SP {
                return self.mov(d, n);
            }
            return self.w(op | d | n << 5);
        }
        if a < 4096 {
            return self.w(op | d | n << 5 | (a as u32) << 10);
        }
        if a < 1 << 24 {
            self.w(op | 1 << 22 | d | n << 5 | (a as u32 >> 12) << 10);
            if a & 4095 != 0 {
                self.w(op | d | d << 5 | (a as u32 & 4095) << 10);
            }
            return;
        }
        let t = if n == X8 { B } else { X8 };
        self.movi(t, v);
        self.w(0x8b206000 | d | n << 5 | t << 16); // add d, n, t, uxtx
    }
    /// Load/store of kind `k` at [n + off].
    fn fits(&self, _: u8, _: i64) -> bool {
        false
    }
    fn store_i(&mut self, _: u8, _: i64, _: u32, _: Option<(u32, u32)>, _: i32) {
        unreachable!()
    }
    #[inline]
    fn memx(&mut self, store: bool, k: u8, r: u32, n: u32, ix: Option<(u32, u32)>, off: i32) {
        let Some((x, s)) = ix else {
            return self.mem(store, k, r, n, off);
        };
        debug_assert!(off == 0);
        let lg = (k & 3) as u32;
        let opc = if store {
            0
        } else if k & 4 != 0 && lg < 2 {
            3
        } else {
            1
        };
        self.w(lg << 30
            | 0x38206800
            | opc << 22
            | (r & 32) << 21
            | (s != 0) as u32 * 0x1000
            | x << 16
            | n << 5
            | r & 31);
    }
    fn mem(&mut self, store: bool, k: u8, r: u32, n: u32, off: i32) {
        let lg = (k & 3) as u32;
        // opc: store 00, load 01, sign-extending load to w 11 (8/16 bit)
        let opc = if store {
            0
        } else if k & 4 != 0 && lg < 2 {
            3
        } else {
            1
        };
        let base = lg << 30 | 0x38000000 | opc << 22 | (r & 32) << 21; // of a vector register s or d
        let r = r & 31;
        if off >= 0 && off & ((1 << lg) - 1) == 0 && off >> lg < 4096 {
            return self.w(base | 1 << 24 | r | n << 5 | (off as u32 >> lg) << 10);
        }
        if (-256..256).contains(&off) {
            return self.w(base | r | n << 5 | (off as u32 & 511) << 12);
        }
        let t = if store && r == X8 { B } else { X8 };
        self.addi(t, n, off as i64);
        self.w(base | 1 << 24 | r | t << 5);
    }
    fn wide(&mut self, store: bool, _lg: u8, v: u32, n: u32, off: i32) {
        let base = 0x3c800000 | (!store as u32) << 22 | v;
        if off >= 0 && off & 15 == 0 && off >> 4 < 4096 {
            return self.w(base | 1 << 24 | n << 5 | (off as u32 >> 4) << 10);
        }
        if (-256..256).contains(&off) {
            return self.w(base | n << 5 | (off as u32 & 511) << 12);
        }
        self.addi(X8, n, off as i64);
        self.w(base | 1 << 24 | X8 << 5);
    }
    fn objaddr(&mut self, r: u32, o: u32) {
        self.codeaddr(r, ROBJ | o);
    }
    fn codeaddr(&mut self, r: u32, target: u32) {
        self.relocs.to_mut().push(Reloc { at: self.code.n as u32, target });
        self.w(0x90000000 | r);
        self.w(0x91000000 | r | r << 5);
    }
    // The loader has put a fn into the descriptor of the static, which gets it in x0 and gives the address there. It
    // changes x16, x17 and x30 besides.
    fn threadaddr(&mut self, r: u32, o: u32) {
        // stp x0, x30, [sp, #-16]!; x0 = descriptor; ldr x8, [x0]; blr x8; mov r, x0; ldp x0, x30, [sp], #16; into x0:
        // ldr x30, [sp, #8]; add sp, sp, #16
        self.w(0xa9bf7be0);
        self.objaddr(0, o);
        self.w(0xf9400008);
        self.w(0xd63f0100);
        if r == 0 {
            self.w(0xf94007fe);
            self.w(0x910043ff);
        } else {
            self.w(0xaa0003e0 | r);
            self.w(0xa8c17be0);
        }
    }
    fn jump(&mut self, b: &Ir, l: u32) {
        self.to_label(b, l, 0x14000000);
    }
    fn branch(&mut self, g: &G, b: &Ir, ins: Inst) {
        let t = ins.op() == op::BRT;
        if rk(ins.a) == TMP && b.insts[ri(ins.a)].goes() == Goes::Branch {
            let c = b.insts[ri(ins.a)];
            if c.op() == op::ISVAR {
                return self.branch_variant(g, b, c, ins);
            }
            let k = self.k(g, b, c.ty);
            if k & FL != 0 {
                self.fcmp(b, k, c.a, c.b);
                return self.to_label(b, ins.b, 0x54000000 | Self::fcc(c.op()) ^ !t as u32);
            }
            // Zero tests need no flags.
            if b.cval(c.b) == Some(0) && matches!(c.op(), op::EQ | op::NE) {
                let r = self.reg(b, c.a, A);
                self.to_label(b, ins.b, 0x34000000 | sf(k) | (((c.op() == op::NE) == t) as u32) << 24 | r);
            } else {
                self.cmp(b, k, c.a, c.b);
                let cc = Self::cc(c.op(), k) ^ !t as u32;
                self.to_label(b, ins.b, 0x54000000 | cc);
            }
        } else {
            let r = self.reg(b, ins.a, A);
            self.to_label(b, ins.b, 0x34000000 | (t as u32) << 24 | r);
        }
    }
    fn test(&mut self, g: &G, b: &Ir, a: Ref) -> Result<bool, u32> {
        // `a` may be a local, whose number says nothing about instructions.
        if rk(a) != TMP || b.insts[ri(a)].goes() != Goes::Branch {
            let r = self.reg(b, a, A);
            self.w(0x7100001f | r << 5);
            return Err(NE);
        } // cmp w, #0
        let c = b.insts[ri(a)];
        if c.op() == op::ISVAR {
            return self.on_variant(g, b, c);
        }
        let k = self.k(g, b, c.ty);
        self.cmp(b, k, c.a, c.b);
        Err(Self::cc(c.op(), k))
    }
    fn pick(&mut self, d: u32, s: u32, cc: u32) {
        self.w(0x9a800000 | d | s << 5 | cc << 12 | d << 16);
    } // csel d, s, d, cc
    fn set_const(&mut self, d: u32, v: i64) {
        self.movi(d, v);
    }
    fn nops(&mut self, n: u32) {
        for _ in 0..n / 4 {
            self.w(0xd503201f);
        }
    }
    fn jump_end(&mut self) {
        self.rets.push(self.code.n as u32);
        self.w(0x14000000);
    }
    fn halt(&mut self) {
        self.w(0xd4200020);
    } // brk #1
    fn jump_cold(&mut self) {
        self.cold_at(self.code.n as u32);
        self.w(0x14000000);
    }
    fn up(&self) -> Option<u32> {
        Some(0)
    }
    fn word(&self) -> u32 {
        if self.save() == 0 && !self.stubs {
            return NONE;
        }
        let p = self.pairs();
        0x0400_0000
            | (0..5).map(|i| (p >> (2 * i) & 1) << i).sum::<u32>()
            | (0..4).map(|i| (p >> (10 + 2 * i) & 1) << (8 + i)).sum::<u32>()
    }
    fn glue_word(n: u32, _: u32) -> u32 {
        0x0400_0000 | if n < 3 { 1 } else { 3 }
    }
    fn trap(&mut self) -> u32 {
        let t = self.code.n as u32;
        if self.save() == 0 {
            self.stand();
        }
        let at = self.code.n as u32;
        self.relocs.to_mut().push(Reloc { at, target: RPANIC });
        self.w(0x94000000);
        t
    }
    fn fence(&mut self, loads: bool) {
        self.w(if loads { 0xd50339bf } else { 0xd5033bbf });
    } // dmb ishld, dmb ish
    fn check(&mut self, b: &Ir, ins: Inst, k: u8) {
        let n = self.reg(b, ins.a, A);
        let y = match b.cval(ins.b) {
            Some(v) if (0..4096).contains(&v) => {
                self.w(0x7100001f | sf(k) | n << 5 | (v as u32) << 10);
                Opnd::Imm(v)
            }
            _ => {
                let m = self.reg(b, ins.b, B);
                self.w(rrr(0x6b00001f | sf(k), 0, n, m));
                Opnd::Reg(m)
            }
        };
        self.opnds = (Opnd::Reg(n), y);
        self.trap_if(match ins.op() {
            op::CHKIDX => HS,
            op::CHKLE => HI,
            _ => EQ,
        });
    }
    fn enter(&mut self) {
        let save = self.save() as i32;
        self.stubs = false;
        if save == 0 {
            if self.frame != 0 {
                self.frame += 16;
            }
        } else if save == 16 {
            self.w(0xa9bf7bfd);
            self.w(0x910003fd);
        }
        // stp x29,x30,[sp,#-16]!; mov x29,sp
        else {
            // As compact unwind info wants it: x29 and x30 on top, right below them the pairs.
            let (mut m, mut off) = (self.pairs(), 0);
            while m != 0 {
                let i = 31 - m.leading_zeros();
                m &= !(1 << i);
                self.pair(i, if off == 0 { 1 << 23 } else { 0 }, if off == 0 { -save } else { off });
                off += 16;
            }
            self.w(0xa9007bfd | (off as u32 / 8) << 15);
            self.w(0x910003fd | (off as u32) << 10); // stp x29,x30,[sp,#off]; add x29,sp,#off
        }
        if self.frame != 0 {
            self.sp_down();
        }
        if self.over() {
            let lg = 31 - self.aligns.leading_zeros();
            self.w(0x910003e0 | A);
            self.w(0x9240001f | (64 - lg) << 16 | (63 - lg) << 10 | A << 5);
        } // mov x16,sp; and sp,x16,#-align
    }
    fn leave(&mut self) {
        let save = self.save() as i32;
        if self.over() {
            self.w(0xd10003bf | (save as u32 - 16) << 10);
        } else if self.frame != 0 {
            self.sp(0x91000000);
        }
        if save == 16 {
            self.w(0xa8c17bfd);
        } else if save != 0 {
            let (mut m, mut off) = (self.pairs(), save - 16);
            self.w(0xa9407bfd | (off as u32 / 8) << 15);
            while m != 0 {
                let i = m.trailing_zeros();
                m &= m - 1;
                off -= 16;
                self.pair(
                    i,
                    if m == 0 { 1 << 22 | 1 << 24 | 1 << 23 } else { 1 << 22 },
                    if m == 0 { save } else { off },
                );
            }
        }
        self.w(0xd65f03c0);
    }
    const KEEPSP: u64 = 0;
    fn stack_param(&self, i: usize) -> (u32, i32) {
        if self.over() {
            return (FP, 16 + (i as i32 - 8) * 8);
        }
        (SP, (self.room() + self.save()) as i32 + (i as i32 - 8) * 8)
    }
    fn give(&mut self, b: &Ir, ins: Inst) {
        if ins.b != NOREF {
            let y = self.reg(b, ins.b, B);
            let x = self.reg(b, ins.a, A);
            if y == 0 {
                self.mov(B, 0);
                self.mov(0, x);
                self.mov(1, B);
            } else if x == 1 {
                self.mov(A, 1);
                self.mov(1, y);
                self.mov(0, A);
            } else {
                self.mov(1, y);
                self.mov(0, x);
            }
        } else {
            let x = self.reg(b, ins.a, 0);
            self.mov(0, x);
        }
    }
    fn call_to(&mut self, _: &G, target: CodeRef) {
        self.relocs
            .to_mut()
            .push(Reloc { at: self.code.n as u32, target: target.bits() });
        self.w(0x94000000);
    }
    fn call_reg(&mut self, r: u32) {
        self.w(0xd63f0000 | r << 5);
    }
    fn tail(&mut self, target: CodeRef) {
        self.relocs
            .to_mut()
            .push(Reloc { at: self.code.n as u32, target: target.bits() });
        self.w(0x14000000);
    }
    fn unless_flag(&mut self, off: i32) -> usize {
        self.mem(false, 8, A, SP, off);
        self.w(0x34000000 | A);
        self.code.n - 4
    }
    fn among(&mut self, k: u8, r: u32, v: i64, n: u32) -> u32 {
        let mut cmp = |r: u32, v: i64| {
            if (0..4096).contains(&v) {
                self.w(0x7100001f | sf(k) | r << 5 | (v as u32) << 10);
            } else {
                self.movi(B, v);
                self.w(rrr(0x6b00001f | sf(k), 0, r, B));
            }
        };
        if n == 1 {
            cmp(r, v);
            return EQ;
        }
        if v == 0 {
            self.mov(A, r);
        } else {
            self.movi(B, v);
            self.w(rrr(0x4b000000 | sf(k), A, r, B));
            if k & 3 < 2 {
                self.w(0x53001c00 | ((k & 1) as u32) << 13 | A | A << 5);
            }
        }
        let n = n as i64;
        if n < 4096 {
            self.w(0x7100001f | sf(k) | A << 5 | (n as u32) << 10);
        } else {
            self.movi(B, n);
            self.w(rrr(0x6b00001f | sf(k), 0, A, B));
        }
        LO
    }
    fn skip_always(&mut self) -> usize {
        self.w(0x14000000);
        self.code.n - 4
    }
    fn skip_if(&mut self, cc: u32) -> usize {
        self.w(0x54000000 | cc);
        self.code.n - 4
    }
    fn jump_if(&mut self, b: &Ir, l: u32, cc: u32) {
        self.to_label(b, l, 0x54000000 | cc);
    }
    fn set_if(&mut self, d: u32, cc: u32) {
        self.w(0x1a9f07e0 | d | (cc ^ 1) << 12);
    }
    fn sext(&mut self, r: u32) {
        self.w(0x93407c00 | r | r << 5);
    }
    fn count_down(&mut self, r: u32, top: u32) {
        self.w(0xf1000400 | r | r << 5);
        self.w(0x54000000 | NE);
        let at = self.code.n - 4;
        self.patch(at, top);
    }
    fn glue_enter(&mut self, n: u32) {
        if n < 3 {
            for w in [0xa9be4ff4, 0xa9017bfd, 0x910043fd] {
                self.w(w);
            }
        }
        // stp x20,x19,[sp,#-32]!; stp x29,x30,[sp,#16]; add x29,sp,#16
        else {
            for w in [0xa9bd57f6, 0xa9014ff4, 0xa9027bfd, 0x910083fd] {
                self.w(w);
            }
        } // stp x22,x21,[sp,#-48]!; stp x20,x19,[sp,#16]; stp x29,x30,[sp,#32]; add x29,sp,#32
    }
    fn glue_leave(&mut self, n: u32) {
        if n < 3 {
            for w in [0xa9417bfd, 0xa8c24ff4] {
                self.w(w);
            }
        } else {
            for w in [0xa9427bfd, 0xa9414ff4, 0xa8c357f6] {
                self.w(w);
            }
        }
    }
    fn ret(&mut self) {
        self.w(0xd65f03c0);
    }
    fn shr(&mut self, r: u32, n: u32) {
        self.w(0xd340fc00 | r | r << 5 | n << 16);
    }
    fn join(&mut self, d: u32, s: u32, n: u32) {
        self.w(0xaa000000 | d | d << 5 | s << 16 | n << 10);
    }
    fn small(&mut self, _: u32, _: u8) {} // whoever passes it has extended it
    fn patch(&mut self, at: usize, t: u32) {
        let d = (t as i32 - at as i32) / 4;
        let mut w = self.code.word(at);
        if w >> 26 == 5 {
            w |= d as u32 & 0x3ff_ffff;
        } else {
            if !(-(1 << 18)..1 << 18).contains(&d) {
                fail(0, "function too large");
            }
            w |= (d as u32 & 0x7_ffff) << 5;
        }
        self.code.put_at(at, w.to_le_bytes());
    }
    fn value(&mut self, g: &G, b: &Ir, i: usize) {
        let mut ins = b.insts[i];
        let (x, y) = (ins.a, ins.b);
        match ins.op() {
            op::LOAD => {
                let k = self.k(g, b, ins.ty);
                let ix = self.ix.take();
                let (n, off) = self.base(b, x, A);
                if k & FL != 0 {
                    let d = self.fdst(b, i);
                    self.memx(false, k, d, n, ix, off + y as i32);
                    return self.ffin(b, i, d);
                }
                let d = self.dst(b, i);
                self.memx(false, k, d, n, ix, off + y as i32);
                self.fin(b, i, d);
                return;
            }
            op::PADD | op::FIELD => {
                let off = if ins.op() == op::PADD {
                    y as i32
                } else {
                    g.field_off(res(g, b.ltres, ins.ty), y) as i32
                };
                return self.address(b, i, x, off);
            }
            op::ELEM => {
                let sz = g.layout(res(g, b.ltres, ins.ty)).size;
                if let Some(c) = b.cval(y) {
                    let o = c.wrapping_mul(sz as i64);
                    if (0..1 << 30).contains(&o) {
                        return self.address(b, i, x, o as i32);
                    }
                }
                if self.scaled(g, b, i, sz, true) {
                    return;
                }
                let idx = self.reg(b, y, B);
                let (n, off) = self.base(b, x, A);
                // d = n + idx * size; the constant offset stays lazy.
                let (n, off) = if n == SP { (SP, off) } else { (n, off) };
                let d = self.dst(b, i);
                if sz == 0 {
                    self.addi(d, n, 0);
                } else if sz.is_power_of_two() && sz.trailing_zeros() <= 4 {
                    self.w(0x8b206000 | d | n << 5 | idx << 16 | sz.trailing_zeros() << 10);
                } else if sz.is_power_of_two() {
                    self.w(0xd3400000
                        | X8
                        | idx << 5
                        | ((64 - sz.trailing_zeros()) & 63) << 16
                        | (63 - sz.trailing_zeros()) << 10);
                    self.w(0x8b206000 | d | n << 5 | X8 << 16);
                } else if sz.trailing_zeros() <= 4 && matches!(sz >> sz.trailing_zeros(), 3 | 5 | 9) {
                    self.w(0x8b000000
                        | X8
                        | idx << 5
                        | idx << 16
                        | ((sz >> sz.trailing_zeros()) - 1).trailing_zeros() << 10);
                    self.w(0x8b206000 | d | n << 5 | X8 << 16 | sz.trailing_zeros() << 10);
                } else {
                    let t = if n == A || idx == A { X8 } else { A };
                    self.movi(t, sz as i64);
                    if n == SP {
                        self.w(0x9b007c00 | X8 | idx << 5 | t << 16);
                        self.w(0x8b206000 | d | SP << 5 | X8 << 16);
                    } else {
                        self.w(0x9b000000 | d | idx << 5 | t << 16 | n << 10);
                    }
                }
                if off != 0 {
                    if b.insts[i].crosses() || !self.loc[i].own {
                        self.addi(d, d, off as i64);
                    } else {
                        self.loc[i] = Loc { k: Lk::Addr, own: true, r: d as u8, off };
                    }
                }
                self.fin(b, i, d);
                return;
            }
            op::CAST => {
                let (from, to) = (self.k(g, b, Ty::of_bits(y)), self.k(g, b, ins.ty));
                if (from | to) & FL != 0 {
                    return self.fcast(b, i, from, to);
                }
                let n = self.reg(b, x, A);
                let d = self.dst(b, i);
                let (sf_, st) = (from & 3, to & 3);
                if st < sf_ || st == sf_ && st < 2 {
                    if st == 2 {
                        self.w(0x2a0003e0 | d | n << 16);
                    } else {
                        self.ext(d, n, to);
                    }
                } else if st == 3 {
                    if from & 4 != 0 && sf_ < 3 {
                        self.w(0x93407c00 | d | n << 5);
                    } else {
                        self.mov(d, n);
                    }
                }
                // Widening within w registers: signed sources are already sign-extended to 32 bits.
                else if st == 1 && from & 4 != 0 && to & 4 == 0 {
                    self.ext(d, n, to);
                } else {
                    self.w(0x2a0003e0 | d | n << 16);
                }
                self.fin(b, i, d);
                return;
            }
            _ => {}
        }
        let k = self.k(g, b, ins.ty);
        if k & FL != 0 {
            return self.fvalue(b, i, k);
        }
        let s = sf(k);
        let small = k & 3 < 2;
        let sg = k & 4 != 0;
        let nochk = b.nochk(g);
        if nochk {
            ins.op = ins.op().wraps().into();
        }
        match ins.op() {
            op::comparison!() => {
                self.cmp(b, k, x, y);
                let d = self.dst(b, i);
                self.w(0x1a9f07e0 | d | (Self::cc(ins.op(), k) ^ 1) << 12);
                self.fin(b, i, d);
            }
            op::ADD | op::SUB | op::WADD | op::WSUB | op::NEG | op::WNEG => {
                let chk = matches!(ins.op(), op::ADD | op::SUB | op::NEG);
                let mut sub = matches!(ins.op(), op::SUB | op::WSUB | op::NEG | op::WNEG);
                let (mut x, mut y) = if matches!(ins.op(), op::NEG | op::WNEG) {
                    (mk(IMM, 0), x)
                } else {
                    (x, y)
                };
                if !sub && b.cval(x).is_some() {
                    std::mem::swap(&mut x, &mut y);
                }
                let isub = sub;
                let n = self.reg(b, x, A);
                let fl = if chk && !small { 1 << 29 } else { 0 };
                let word = match b.cval(y) {
                    // Immediates keep carry semantics only when not negated.
                    Some(v) if n != ZR && (0..4096).contains(&v) => {
                        0x11000000 | n << 5 | (v as u32) << 10 | (sub as u32) << 30
                    }
                    Some(v) if n != ZR && (-4095..0).contains(&v) && (sg || !chk) => {
                        sub = !sub;
                        0x11000000 | n << 5 | ((-v) as u32) << 10 | (sub as u32) << 30
                    }
                    _ => {
                        let m = self.reg(b, y, B);
                        0x0b000000 | n << 5 | m << 16 | (sub as u32) << 30
                    }
                };
                let d = self.dst(b, i);
                if small {
                    if !chk {
                        self.w(word | d);
                        self.ext(d, d, k);
                    } else {
                        // cmp r, r.ext
                        self.w(word | X8);
                        self.w(0x6b20001f | X8 << 5 | X8 << 16 | ((k & 3) as u32 | if sg { 4 } else { 0 }) << 13);
                        self.trap_if(NE);
                        self.mov(d, X8);
                    }
                } else {
                    self.w(word | d | s | fl);
                    if chk {
                        self.trap_if(if sg {
                            VS
                        } else if isub {
                            LO
                        } else {
                            HS
                        });
                    }
                }
                self.fin(b, i, d);
            }
            op::ALOAD if y != 0 => {
                let (n, off) = self.base(b, x, A);
                let d = self.dst(b, i);
                self.memx(false, k, d, n, None, off);
                self.fin(b, i, d);
            }
            op::ALOAD => {
                let n = self.plain_at(b, x);
                let d = self.dst(b, i);
                self.w(0x08dffc00 | ((k & 3) as u32) << 30 | n << 5 | d);
                if small && sg {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            op::ASTORE => {
                let m = self.reg(b, y, B);
                let n = self.plain_at(b, x);
                self.w(0x089ffc00 | ((k & 3) as u32) << 30 | n << 5 | m);
            }
            op::exchange!() => {
                let mut m = self.reg(b, y, B);
                let n = self.plain_at(b, x);
                if ins.op() == op::AAND {
                    self.w(0x2a2003e0 | 1 << 31 | X8 | m << 16);
                    m = X8;
                } // clears the others
                let d = self.dst(b, i);
                let o = match ins.op() {
                    op::AXCHG => 8,
                    op::AADD => 0,
                    op::AAND => 1,
                    op::AXOR => 2,
                    op::AOR => 3,
                    op::AMAX => 6 - sg as u32 * 2,
                    _ => 7 - sg as u32 * 2,
                };
                self.w(0x38e00000 | ((k & 3) as u32) << 30 | o << 12 | m << 16 | n << 5 | d);
                if small && sg {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            op::ACAS => {
                let m = self.reg(b, b.extra[y as usize + 1], B);
                let n = self.plain_at(b, x);
                let o = self.reg(b, b.extra[y as usize], X8);
                self.mov(X8, o);
                self.w(0x08e0fc00 | ((k & 3) as u32) << 30 | X8 << 16 | n << 5 | m);
                let d = self.dst(b, i);
                if small {
                    self.ext(d, X8, k);
                } else {
                    self.mov(d, X8);
                }
                self.fin(b, i, d);
            }
            op::UN => {
                let n = self.reg(b, x, A);
                let d = self.dst(b, i);
                match y {
                    un::CTPOP => {
                        self.w(0x1e270000 | (s >> 31) * 0x80400000 | n << 5);
                        self.w(0x0e205800);
                        self.w(0x0e31b800);
                        self.w(0x1e260000 | d);
                    } // fmov, cnt, addv
                    un::CTZ => {
                        self.w(0x5ac00000 | s | n << 5 | X8);
                        self.w(0x5ac01000 | s | X8 << 5 | d);
                    }
                    _ => self.w(match y {
                        un::CLZ => 0x5ac01000,
                        un::BSWAP => 0x5ac00800 | s >> 31 << 10,
                        _ => 0x5ac00000,
                    } | s
                        | n << 5
                        | d),
                }
                self.fin(b, i, d);
            }
            op::ROR => {
                let n = self.reg(b, x, A);
                if let Some(v) = b.cval(y) {
                    let d = self.dst(b, i);
                    self.w(ror(s, d, n, v));
                    return self.fin(b, i, d);
                }
                let m = self.reg(b, y, B);
                let d = self.dst(b, i);
                self.w(rrr(0x1ac02c00 | s, d, n, m));
                self.fin(b, i, d);
            }
            op::BITS => {
                let n = self.freg(b, x, Self::FA) & 31;
                let d = self.dst(b, i);
                self.w(if s != 0 { 0x9e660000 } else { 0x1e260000 } | n << 5 | d);
                self.fin(b, i, d);
            }
            op::UMULH => {
                let n = self.reg(b, x, A);
                let m = self.reg(b, y, B);
                let d = self.dst(b, i);
                self.w(rrr(0x9bc07c00, d, n, m));
                self.fin(b, i, d);
            }
            op::WMUL
                if b.cval(y)
                    .is_some_and(|v| v > 1 && matches!(v >> v.trailing_zeros(), 1 | 3 | 5 | 9)) =>
            {
                // An addition of itself, shifted, and a shift: a cycle each, a multiplication takes three.
                let v = b.cval(y).unwrap();
                let (e, m) = (v.trailing_zeros(), v >> v.trailing_zeros());
                let mut n = self.reg(b, x, A);
                let d = self.dst(b, i);
                if m != 1 {
                    self.w(0x0b000000 | s | d | n << 5 | n << 16 | (m - 1).trailing_zeros() << 10);
                    n = d;
                }
                let w = if s != 0 { 64 } else { 32 };
                if e >= w {
                    self.movi(d, 0);
                } else if e != 0 {
                    self.w(0x53000000
                        | s
                        | if s != 0 { 1 << 22 } else { 0 }
                        | d
                        | n << 5
                        | ((w - e) % w) << 16
                        | (w - 1 - e) << 10);
                }
                if small {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            op::MUL | op::WMUL => {
                let n = self.reg(b, x, A);
                let m = self.reg(b, y, B);
                let d = self.dst(b, i);
                if ins.op() == op::WMUL {
                    self.w(rrr(0x1b007c00 | s, d, n, m));
                    if small {
                        self.ext(d, d, k);
                    }
                } else if small {
                    self.w(rrr(0x1b007c00, X8, n, m));
                    self.w(0x6b20001f | X8 << 5 | X8 << 16 | ((k & 3) as u32 | if sg { 4 } else { 0 }) << 13);
                    self.trap_if(NE);
                    self.mov(d, X8);
                } else if k & 3 == 2 {
                    self.w(rrr(if sg { 0x9b207c00 } else { 0x9ba07c00 }, X8, n, m));
                    self.w(0xeb20001f | X8 << 5 | X8 << 16 | (if sg { 6 } else { 2 }) << 13);
                    self.trap_if(NE);
                    self.w(0x2a0003e0 | d | X8 << 16);
                } else {
                    self.w(rrr(if sg { 0x9b407c00 } else { 0x9bc07c00 }, X8, n, m));
                    self.w(rrr(0x9b007c00, d, n, m));
                    if sg {
                        self.w(0xeb00001f | X8 << 5 | d << 16 | 2 << 22 | 63 << 10);
                    } else {
                        self.w(0xf100001f | X8 << 5);
                    }
                    self.trap_if(NE);
                }
                self.fin(b, i, d);
            }
            op::DIV | op::REM => {
                let rem = ins.op() == op::REM;
                let cy = b.cval(y);
                if let (Some(v), false) = (cy, sg) {
                    if v > 0 && (v as u64).is_power_of_two() {
                        let n = self.reg(b, x, A);
                        let d = self.dst(b, i);
                        let lg = v.trailing_zeros();
                        if rem {
                            if v == 1 {
                                self.movi(d, 0);
                            } else {
                                let e = logimm(v as u64 - 1, k & 3 == 3).unwrap();
                                self.w(0x12000000 | s | d | n << 5 | e);
                            }
                        } else if lg == 0 {
                            self.mov(d, n);
                        } else if k & 3 == 3 {
                            self.w(0xd3400000 | d | n << 5 | lg << 16 | 63 << 10);
                        } else {
                            self.w(0x53000000 | d | n << 5 | lg << 16 | 31 << 10);
                        }
                        return self.fin(b, i, d);
                    }
                }
                if let (Some(v), true) = (cy, b.lib & crate::pre::OPT != 0 || self.opt(g).has(crate::opt::DIV)) {
                    if self.div_by(b, i, k, v) {
                        return;
                    }
                }
                let n = self.reg(b, x, A);
                let m = self.reg(b, y, B);
                if cy.is_none() || cy == Some(0) {
                    self.cur |= BY0;
                    self.cold_at(self.code.n as u32);
                    self.cur &= !BY0;
                    self.w(0x34000000 | s | m);
                }
                if sg && (cy.is_none() || cy == Some(-1)) {
                    // Overflow iff m == -1 and n == MIN: cmn m,#1; ccmp n,#1,#0,eq ; b.vs (n - 1 overflows only for
                    // MIN)
                    if small {
                        self.movi(X8, wrap(1 << ((8 << (k & 3)) - 1), k));
                        self.w(0x3100041f | m << 5);
                        self.w(0x7a400000 | n << 5 | X8 << 16);
                        self.trap_if(EQ);
                    } else {
                        self.w(0x3100041f | s | m << 5);
                        self.w(0x7a400800 | s | n << 5 | 1 << 16);
                        self.trap_if(VS);
                    }
                }
                let d = self.dst(b, i);
                let div = if sg { 0x1ac00c00 } else { 0x1ac00800 } | s;
                if rem {
                    self.w(rrr(div, X8, n, m));
                    self.w(0x1b008000 | s | d | X8 << 5 | m << 16 | n << 10);
                } else {
                    self.w(rrr(div, d, n, m));
                }
                self.fin(b, i, d);
            }
            op::SHL | op::SHR => {
                let bits = 8u32 << (k & 3);
                let n = self.reg(b, x, A);
                if let Some(v) = b.cval(y).map(|v| if nochk { v & (bits as i64 - 1) } else { v }) {
                    if (0..bits as i64).contains(&v) {
                        let v = v as u32;
                        let d = self.dst(b, i);
                        let w = if s != 0 { 64 } else { 32 };
                        let nn = if s != 0 { 1 << 22 } else { 0 };
                        if ins.op() == op::SHL {
                            self.w(0x53000000 | s | nn | d | n << 5 | ((w - v) % w) << 16 | (w - 1 - v) << 10);
                            if small {
                                self.ext(d, d, k);
                            }
                        } else {
                            self.w(if sg { 0x13000000 } else { 0x53000000 }
                                | s
                                | nn
                                | d
                                | n << 5
                                | v << 16
                                | (w - 1) << 10);
                        }
                        return self.fin(b, i, d);
                    }
                }
                let mut m = self.reg(b, y, B);
                // Negative amounts are huge when viewed unsigned at the register width of canonical small values.
                // Without the check the shift itself takes the amount modulo 32 or 64.
                if b.below(y, bits) {
                } else if !nochk {
                    self.w(0xf100001f | m << 5 | bits << 10);
                    self.trap_if(HS);
                } else if small {
                    self.w(0x12000000 | B | m << 5 | logimm(bits as u64 - 1, false).unwrap());
                    m = B;
                }
                let d = self.dst(b, i);
                self.w(rrr(
                    if ins.op() == op::SHL {
                        0x1ac02000
                    } else if sg {
                        0x1ac02800
                    } else {
                        0x1ac02400
                    } | s,
                    d,
                    n,
                    m,
                ));
                if small && ins.op() == op::SHL {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            op::AND | op::OR | op::XOR => {
                let (x, y) = if b.cval(x).is_some() { (y, x) } else { (x, y) };
                let n = self.reg(b, x, A);
                let o = match ins.op() {
                    op::AND => 0u32,
                    op::OR => 1,
                    _ => 2,
                } << 29;
                if let Some(e) = b.cval(y).and_then(|v| logimm(v as u64, s != 0)) {
                    let d = self.dst(b, i);
                    self.w(0x12000000 | o | s | d | n << 5 | e);
                    return self.fin(b, i, d);
                }
                let m = self.reg(b, y, B);
                let d = self.dst(b, i);
                self.w(rrr(0x0a000000 | o | s, d, n, m));
                self.fin(b, i, d);
            }
            op::NOT if ins.ty.is_local() && res(g, b.ltres, ins.ty) == t::BOOL || ins.ty == t::BOOL => {
                let m = self.reg(b, x, A);
                let d = self.dst(b, i);
                self.w(0x52000000 | d | m << 5);
                self.fin(b, i, d);
            }
            op::NOT => {
                let m = self.reg(b, x, A);
                let d = self.dst(b, i);
                self.w(0x2a2003e0 | s | d | m << 16);
                if small && !sg {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            _ => unreachable!("op {:?}", ins.op()),
        }
    }
    fn place(&mut self, b: &Ir, at: u32, n: usize, _: Ref, _: Ref) {
        // Every live temporary is one of our arguments (others became locals). Vacate argument
        // registers held by the wrong argument.
        for j in 0..n.min(8) {
            let r = self.owner[j];
            if self.free >> j & 1 == 0 && r != u32::MAX {
                let ok = at != NONE
                    && b.extra[at as usize + j] == r
                    && self.loc[r as usize].k == Lk::Reg
                    && self.loc[r as usize].r as usize == j;
                if !ok {
                    let l = self.loc[r as usize];
                    let d = self.alloc(r);
                    if l.k == Lk::Addr {
                        self.addi(d, l.r as u32, l.off as i64);
                    } else {
                        self.mov(d, j as u32);
                    }
                    self.loc[r as usize] = Loc { k: Lk::Reg, own: true, r: d as u8, off: 0 };
                    self.free |= 1 << j;
                }
            }
        }
        for j in 8..n {
            let (a, o, k) = if at == NONE {
                self.fl[j]
            } else {
                (b.extra[at as usize + j], 0, 0)
            };
            let r = if k != 0 {
                let (n, off) = self.base(b, a, A);
                self.mem(false, k, A, n, off + o);
                A
            } else {
                self.reg(b, a, A)
            };
            self.mem(true, KPTR, r, SP, (j as i32 - 8) * 8);
        }
        for j in 0..n.min(8) {
            let (a, o, k) = if at == NONE {
                self.fl[j]
            } else {
                (b.extra[at as usize + j], 0, 0)
            };
            let d = j as u32;
            if k != 0 {
                let (n, off) = self.base(b, a, d);
                self.piece(k, d, n, off + o);
            } else if rk(a) == TMP && !b.insts[ri(a)].crosses() && self.loc[ri(a)].k == Lk::Addr {
                let (n, off) = self.base(b, a, d);
                self.addi(d, n, off as i64);
            } else if let Some(v) = b.cval(a) {
                self.movi(d, v);
            } else {
                let r = self.reg(b, a, d);
                self.mov(d, r);
            }
            self.free &= !(1 << j); // hold it until the call
            self.owner[j] = u32::MAX;
        }
    }
    fn simd(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        self.simd1(g, b, i)
    }
    fn blob(&mut self, g: &G, b: &Ir, x: usize) -> usize {
        self.blob1(g, b, x)
    }
    fn result(&mut self, b: &Ir, i: usize) {
        let ins = b.insts[i];
        if ins.crosses() {
            let h = self.home[cross(b, i)];
            if h < 0 {
                self.mem(true, KPTR, 0, SP, !h);
            } else if h != i32::MAX {
                self.mov(h as u32, 0);
            }
        } else if ins.uses != 0 {
            self.free &= !1;
            self.owner[0] = i as u32;
            self.loc[i] = Loc { k: Lk::Reg, own: true, r: 0, off: 0 };
            if i + 1 < b.insts.len() && b.insts[i + 1].op() == op::RET2 {
                self.free &= !2;
                let r = self.alloc(i as u32);
                self.mov(r, 0);
                self.loc[i].r = r as u8;
                self.free |= 3;
            }
        }
    }
    const VECS: bool = true;
    fn vec_mem(&mut self, store: bool, r: u32, bytes: u32, n: u32, off: i32) {
        self.vmem(store, bytes, r, n, off);
    }
    fn vec_mov(&mut self, d: u32, s: u32, _: u32) {
        if d != s {
            self.w(0x4ea0_1c00 | s << 16 | s << 5 | d); // mov vd.16b, vs.16b
        }
    }
    fn vec_end(&mut self) {}
    fn copy16(&mut self, d: u32, doff: i32, s: u32, soff: i32) {
        self.copy(d, doff, s, soff, 16);
    }
    fn copy(&mut self, d: u32, mut doff: i32, s: u32, mut soff: i32, size: u32) {
        let mut n = size;
        let (mut d, mut s) = (d, s);
        if n > 128 {
            // Loop over 32-byte blocks with post-indexed q pairs.
            self.addi(X8, s, soff as i64);
            self.addi(A, d, doff as i64);
            self.movi(B, (n / 32) as i64);
            self.w(0xacc10400 | X8 << 5); // ldp q0,q1,[x8],#32
            self.w(0xac810400 | A << 5);
            self.w(0xf1000400 | B | B << 5);
            self.w(0x54000001 | (-3i32 as u32 & 0x7ffff) << 5);
            n %= 32;
            d = A;
            s = X8;
            doff = 0;
            soff = 0;
        }
        let far = |o: i32| !(0..=1008 - 128).contains(&o) || o & 15 != 0;
        if n >= 32 && (far(doff) || far(soff)) && s != X8 {
            if far(soff) {
                self.addi(X8, s, soff as i64);
                s = X8;
                soff = 0;
            }
            if far(doff) {
                let t = if s == A || s == B {
                    if s == A {
                        B
                    } else {
                        A
                    }
                } else {
                    B
                };
                self.addi(t, d, doff as i64);
                d = t;
                doff = 0;
            }
        }
        while n >= 32 {
            self.w(0xad400400 | s << 5 | (soff as u32 / 16) << 15);
            self.w(0xad000400 | d << 5 | (doff as u32 / 16) << 15);
            n -= 32;
            soff += 32;
            doff += 32;
        }
        while n > 0 {
            let lg = if n >= 16 { 4 } else { 31 - n.leading_zeros() };
            // A word goes through a general register: it was mostly just stored from one and is loaded into one next,
            // and both ways over v0 cost some cycles more.
            if lg == 3
                && [soff, doff]
                    .iter()
                    .all(|o| (-256..256).contains(o) || o & 7 == 0 && (0..4096 * 8).contains(o))
            {
                if let Some(t) = [B, A].into_iter().find(|t| *t != d && *t != s) {
                    for (st, r, o) in [(0u32, s, soff), (1, d, doff)] {
                        self.w(if o >= 0 && o & 7 == 0 {
                            0xf9400000 | (o as u32 >> 3) << 10
                        } else {
                            0xf8400000 | (o as u32 & 511) << 12
                        } ^ st << 22
                            | r << 5
                            | t);
                    }
                    n -= 8;
                    soff += 8;
                    doff += 8;
                    continue;
                }
            }
            for (st, r, o) in [(0u32, s, soff), (1, d, doff)] {
                // SIMD register transfers: size:111101:opc
                let (sz, opc) = if lg == 4 { (0, 2 | (st ^ 1)) } else { (lg, st ^ 1) };
                let base = sz << 30 | 0x3c000000 | opc << 22;
                if o >= 0 && o & ((1 << lg) - 1) == 0 && o >> lg < 4096 {
                    self.w(base | 1 << 24 | r << 5 | (o as u32 >> lg) << 10);
                } else if (-256..256).contains(&o) {
                    self.w(base | r << 5 | (o as u32 & 511) << 12);
                } else {
                    let t = if r != X8 && s != X8 {
                        X8
                    } else if r != B && s != B && d != B {
                        B
                    } else {
                        A
                    };
                    self.movi(t, o as i64);
                    self.w(base | 0x206800 | r << 5 | t << 16);
                }
            }
            n -= 1 << lg;
            soff += 1 << lg;
            doff += 1 << lg;
        }
    }
    fn fill(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let e = ins.a as usize;
        let l = g.layout(res(g, b.ltres, ins.ty));
        let (dp, doff, val, cnt) =
            (b.extra[e], b.extra[e + 1], b.extra[e + 2], g.flen(b.ltres, Len::of_bits(b.extra[e + 3]), l.size));
        if l.size == 0 || cnt == 0 {
            self.drop1(b, dp);
            self.drop1(b, val);
            return;
        }
        // One of the size of a number that is in memory is loaded.
        let mem = ins.is_from_address() && matches!(l.size, 1 | 2 | 4 | 8);
        if mem || l.kind != 0 && !ins.is_from_address() {
            let lg = l.size.trailing_zeros();
            let bytes = cnt as u64 * l.size as u64;
            // Splat into q0, then store in the widest units; the tail uses a single overlapping store.
            if !mem && b.cval(val) == Some(0) {
                self.w(0x6f00e400);
            } else {
                let v = if mem {
                    let (s, so) = self.base(b, val, A);
                    self.mem(false, 8 | lg as u8, A, s, so);
                    A
                } else {
                    self.ireg(b, val, A)
                };
                self.w(0x4e000c00 | v << 5 | 1 << (16 + lg));
            }
            let (n, off) = self.base(b, dp, B);
            if bytes < 16 {
                let mut o = 0;
                let mut left = bytes as u32;
                while left > 0 {
                    let g = (31 - left.leading_zeros()).min(3);
                    self.addi(X8, n, (off + doff as i32) as i64 + o);
                    self.w(g << 30 | 0x3d000000 | X8 << 5);
                    left -= 1 << g;
                    o += 1 << g;
                }
                return;
            }
            self.addi(X8, n, (off + doff as i32) as i64);
            let blocks = bytes / 32;
            if blocks > 4 {
                self.movi(B, blocks as i64);
                self.w(0xac810000 | X8 << 5);
                self.w(0xf1000400 | B | B << 5);
                self.w(0x54000001 | (-2i32 as u32 & 0x7ffff) << 5);
            } else {
                for _ in 0..blocks {
                    self.w(0xac810000 | X8 << 5);
                }
            }
            let left = (bytes % 32) as u32;
            if left >= 16 {
                self.w(0x3d800000 | X8 << 5);
                if left > 16 {
                    self.w(0x3c800000 | X8 << 5 | ((left as i32 - 16) as u32 & 511) << 12);
                }
            } else if left > 0 {
                self.w(0x3c800000 | X8 << 5 | ((left as i32 - 16) as u32 & 511) << 12);
            }
            return;
        }
        // Aggregate element: copy it `cnt` times. Loop state lives in stack-free temporaries.
        let (s, so) = self.base(b, val, A);
        let src = self.alloc(u32::MAX);
        self.addi(src, s, so as i64);
        let (n, off) = self.base(b, dp, B);
        let dst = self.alloc(u32::MAX);
        self.addi(dst, n, (off + doff as i32) as i64);
        let c = self.alloc(u32::MAX);
        self.movi(c, cnt as i64);
        let top = self.code.n as i32;
        self.copy(dst, 0, src, 0, l.size);
        self.addi(dst, dst, l.size as i64);
        self.w(0xf1000400 | c | c << 5);
        let d = (top - self.code.n as i32) / 4;
        self.w(0x54000001 | (d as u32 & 0x7ffff) << 5);
        self.release(src);
        self.release(dst);
        self.release(c);
    }
}
