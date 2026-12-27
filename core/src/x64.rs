//! x86-64 (System V, baseline SSE2): how the walker's steps in `cg.rs` are encoded.
//!  rax and r11 are operand scratch, as x16 and x17 are on arm64. r8-r10 hold temporaries; r8 and r9 are also arguments
//! 4 and 5, so arguments are placed with a parallel move. Division and shifts by a variable borrow rdx and rcx.
//! Relocations and patched jumps point at a 32-bit field that counts from its own end.
use crate::{
    cg::*,
    features::isa,
    glob::*,
    ir::*,
    opt::{magic, smagic},
    places::*,
};

pub struct X64;
const RAX: u32 = 0;
const RCX: u32 = 1;
const RDX: u32 = 2;
const RSP: u32 = 4;
const RSI: u32 = 6;
const RDI: u32 = 7;
const A: u32 = RAX;
const B: u32 = 11;
// What an instruction needs in front of its opcode.
const W: u32 = 1; // 64 bits
const P16: u32 = 2; // 16 bits
const P8: u32 = 4; // names byte registers
const F3: u32 = 8;
const F2: u32 = 16;
const L256: u32 = 32; // 32 bytes, with `vex`
                      // Conditions; an odd one is the opposite of the even one before.
const O: u32 = 0;
const LO: u32 = 2;
const HS: u32 = 3;
const EQ: u32 = 4;
const NE: u32 = 5;
const LS: u32 = 6;
const HI: u32 = 7;
const LT: u32 = 12;
const GE: u32 = 13;
const LE: u32 = 14;
const GT: u32 = 15;
const P: u32 = 10;
const NP: u32 = 11;
const S: u32 = 8;
const NS: u32 = 9;
// Opcodes; of two bytes, the first is the low one.
const LEA: u32 = 0x8d;
const MOVUPS: u32 = 0x100f;
const MOVZX: u32 = 0xb60f;
const MOVSX: u32 = 0xbe0f;
const IMUL: u32 = 0xaf0f;
/// Second operand of an ALU instruction.
#[derive(Clone, Copy)]
enum Src {
    R(u32),
    M(i32),
    I(i32),
}

/// Width flags of kind `k` for instructions that exist for 32 and 64 bits.
#[inline]
fn wd(k: u8) -> u32 {
    (k & 3 == 3) as u32
}
#[inline]
fn fits8(v: i32) -> bool {
    v as i8 as i32 == v
}

/// Prefix of an instruction for one float of kind `k`.
pub fn fp(k: u8) -> u32 {
    if k & 3 == 3 {
        F2
    } else {
        F3
    }
}
/// The prefix that says which of up to four instructions an opcode is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Prefix {
    No,
    P66,
    F3,
    F2,
}
/// The table that an opcode is of: behind `0f`, `0f38` or `0f3a`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Map {
    Plain,
    M38,
    M3a,
}
/// What an instruction for vectors does.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Opcode {
    pub prefix: Prefix,
    pub map: Map,
    pub op: u8,
    /// With 64 bits of a general register.
    pub wide: bool,
}
/// What it does that to: the byte `mode` without the first register, `reg`; the registers with all four bits.
#[derive(Clone, Copy)]
pub struct Operands {
    pub mode: u8,
    pub reg: u32,
    pub index: u32,
    pub base: u32,
}
impl Operands {
    /// Two registers, and no memory.
    pub fn registers(reg: u32, other: u32) -> Self {
        Operands { mode: 0xc0 | (other & 7) as u8, reg, index: 0, base: other }
    }
    fn has_memory(self) -> bool {
        self.mode < 0xc0
    }
}
/// The bytes of an instruction up to the one that names its registers, the first one lowest.
struct Start {
    bytes: u64,
    len: usize,
}
/// Where the form of AVX of an instruction with two operands has its third one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Vexed {
    /// It has none: the result does not depend on what was in the register.
    Two,
    /// The first operand is the register of the result.
    Three,
    /// The register of the result is the one at the end: shifts by a number, and `movss` the other way round.
    End,
}
/// The form of AVX of `o`; `memory`: its last operand is there and no register. `None`: there is none, or it is no
/// vector instruction. The test below asks a disassembler about each.
pub fn vexed(o: Opcode, memory: bool) -> Option<Vexed> {
    use {Map::*, Prefix::*, Vexed::*};
    Some(match (o.map, o.prefix, o.op) {
        // movups, movupd; movss and movsd leave the rest of the register if both are registers
        (Plain, No | P66, 0x10 | 0x11) => Two,
        (Plain, F3 | F2, 0x10 | 0x11) if memory => Two,
        (Plain, F3 | F2, 0x10) => Three,
        // the result is the register at the end
        (Plain, F3 | F2, 0x11) => End,
        (Plain, No | P66, 0x12 | 0x14 | 0x15 | 0x16) => Three,
        (Plain, No | P66, 0x13 | 0x17 | 0x28 | 0x29 | 0x2b | 0x2e | 0x2f | 0x50) => Two,
        // movsldup, movshdup, movddup
        (Plain, F3, 0x12 | 0x16) | (Plain, F2, 0x12) => Two,
        // from a number, and to one
        (Plain, F3 | F2, 0x2a) => Three,
        (Plain, F3 | F2, 0x2c | 0x2d) => Two,
        // roots and the like: only of one lane do they leave the rest
        (Plain, No | P66, 0x51) | (Plain, No, 0x52 | 0x53) => Two,
        (Plain, F3 | F2, 0x51) | (Plain, F3, 0x52 | 0x53) => Three,
        (Plain, No | P66, 0x54..=0x57) => Three,
        (Plain, _, 0x58 | 0x59 | 0x5c..=0x5f) => Three,
        (Plain, No | P66, 0x5a) | (Plain, No | P66 | F3, 0x5b) => Two,
        (Plain, F3 | F2, 0x5a) => Three,
        (Plain, P66, 0x60..=0x6d) => Three,
        (Plain, P66, 0x6e | 0x7e | 0x6f | 0x7f | 0xd6 | 0xd7 | 0xe6 | 0xe7) => Two,
        (Plain, F3, 0x6f | 0x7f | 0x7e | 0xe6) | (Plain, F2, 0xe6 | 0xf0) => Two,
        (Plain, P66 | F3 | F2, 0x70) => Two,
        (Plain, P66, 0x71..=0x73) if !memory => End,
        (Plain, P66, 0x74..=0x76) => Three,
        (Plain, P66 | F2, 0x7c | 0x7d | 0xd0) => Three,
        (Plain, _, 0xc2) => Three,
        (Plain, P66, 0xc4) => Three,
        (Plain, P66, 0xc5) => Two,
        (Plain, No | P66, 0xc6) => Three,
        (Plain, P66, 0xd1..=0xd5 | 0xd8..=0xe5 | 0xe8..=0xef | 0xf1..=0xf6 | 0xf8..=0xfe) => Three,
        (M38, P66, 0x00..=0x0b | 0x28 | 0x29 | 0x2b | 0x37..=0x40 | 0xdc..=0xdf) => Three,
        (M38, P66, 0x17 | 0x1c..=0x1e | 0x20..=0x25 | 0x2a | 0x30..=0x35 | 0x41 | 0xdb) => Two,
        (M3a, P66, 0x08 | 0x09 | 0x14..=0x17 | 0x60..=0x63 | 0xdf) => Two,
        (M3a, P66, 0x0a..=0x0f | 0x20..=0x22 | 0x40..=0x42 | 0x44) => Three,
        _ => return None,
    })
}
/// `o` in the form of AVX.
fn vex_start(o: Opcode, at: Operands) -> Option<Start> {
    let third = match vexed(o, at.has_memory())? {
        Vexed::Two => 0,
        Vexed::Three => at.reg,
        Vexed::End => at.base,
    };
    let last = (!third & 15) << 3 | o.prefix as u32;
    let modrm = at.mode as u32 | (at.reg & 7) << 3;
    let near = |r: u32, bit: u32| if r < 8 { bit } else { 0 };
    Some(if o.map == Map::Plain && !o.wide && (at.index | at.base) < 8 {
        let p = near(at.reg, 0x80) | last;
        Start {
            bytes: (0xc5 | p << 8 | (o.op as u32) << 16) as u64 | (modrm as u64) << 24,
            len: 4,
        }
    } else {
        let p = near(at.reg, 0x80) | near(at.index, 0x40) | near(at.base, 0x20) | (o.map as u32 + 1);
        let bytes = 0xc4
            | (p as u64) << 8
            | ((o.wide as u32) << 7 | last) as u64 * 0x1_0000
            | (o.op as u64) << 24
            | (modrm as u64) << 32;
        Start { bytes, len: 5 }
    })
}
/// `op` as `Cg::rr` has it, with `0f` in its low byte.
fn opcode(f: u32, op: u32) -> Opcode {
    Opcode { prefix: prefix(f), map: Map::Plain, op: (op >> 8) as u8, wide: f & W != 0 }
}
/// That of the flags `f` as `Cg::head` has them.
fn prefix(f: u32) -> Prefix {
    match f & (P16 | F3 | F2) {
        P16 => Prefix::P66,
        F3 => Prefix::F3,
        F2 => Prefix::F2,
        _ => Prefix::No,
    }
}
const XA: u32 = 32;
const XB: u32 = 33;

impl Cg<X64> {
    /// Appends the low `n` bytes of `x`.
    #[inline(always)]
    pub fn e(&mut self, x: u64, n: usize) {
        unsafe {
            (self.code.p.add(self.code.n) as *mut u64).write_unaligned(x);
        }
        self.code.n += n;
    }
    /// Prefixes, opcode and ModRM byte `m`, whose register fields are `r`, `x` (index) and `b` (rm or base).
    #[inline(always)]
    fn head(&mut self, f: u32, op: u32, m: u32, r: u32, x: u32, b: u32) {
        let mut n = 1 + (op & 0xff == 0x0f) as usize;
        let mut v = op as u64 | ((m | (r & 7) << 3) as u64) << (8 * n);
        n += 1;
        let rex = 0x40 | (f & W) << 3 | (r >> 3) << 2 | (x >> 3) << 1 | b >> 3;
        if rex != 0x40 || f & P8 != 0 {
            v = v << 8 | rex as u64;
            n += 1;
        }
        if f & (P16 | F3 | F2) != 0 {
            v = v << 8
                | if f & F3 != 0 {
                    0xf3
                } else if f & F2 != 0 {
                    0xf2
                } else {
                    0x66
                };
            n += 1;
        }
        self.e(v, n);
    }
    /// The same in the form of AVX, if there is one: false if not. After 32 bytes in the old form each of these waits
    /// for what was in its register, or the processor puts the high halves away and takes them back, for about 100
    /// cycles each time: docs/research/cpu-costs.md.
    pub fn as_vex(&mut self, o: Opcode, at: Operands) -> bool {
        let start = vex_start(o, at);
        if let Some(s) = &start {
            self.e(s.bytes, s.len);
        }
        start.is_some()
    }
    /// An instruction with three registers, `v` the first operand: `map` of opcodes (1: `0f`, 2: `0f38`, 3: `0f3a`),
    /// `f` as elsewhere.
    fn vex(&mut self, f: u32, map: u32, op: u32, r: u32, v: u32, m: u32) {
        let pp = match f & (P16 | F3 | F2) {
            P16 => 1,
            F3 => 2,
            F2 => 3,
            _ => 0,
        };
        let last = (!v & 15) << 3 | pp | if f & L256 != 0 { 4 } else { 0 };
        let modrm = 0xc0 | (r & 7) << 3 | m & 7;
        if map == 1 && f & W == 0 && m < 8 {
            let b = if r < 8 { 0x80 } else { 0 } | last;
            return self.e((0xc5 | b << 8 | op << 16) as u64 | (modrm as u64) << 24, 4);
        }
        let b = if r < 8 { 0x80 } else { 0 } | 0x40 | if m < 8 { 0x20 } else { 0 } | map;
        self.e(
            0xc4 | (b as u64) << 8 | ((f & W) << 7 | last) as u64 * 0x1_0000 | (op as u64) << 24 | (modrm as u64) << 32,
            5,
        );
    }
    pub fn can(&self, isa: u32) -> bool {
        self.isa_bits & isa != 0
    }
    /// `d` = `n` op `m` for floats, where `op` has two bytes. `d` may be either of them only if `commutes`, or with
    /// AVX.
    fn float_op(&mut self, f: u32, op: u32, d: u32, n: u32, m: u32) {
        if self.can(isa::AVX) {
            self.vex(f, 1, op >> 8, d & 31, n & 31, m & 31);
        } else {
            self.mov(d, n);
            self.vv(f, op, d, m);
        }
    }
    /// How many bits of `n` are set, of 32 or 64, without an instruction for that. Uses `A` and `B`.
    #[cold]
    fn count_bits(&mut self, k: u8, d: u32, n: u32) {
        let w = wd(k);
        // Constants of 64 bits need a register.
        let spare = self.free & 0xffff & !(1 << A | 1 << B | 1 << n | 1 << d);
        let (c, save) = if d != A && d != B && d != n {
            (d, false)
        } else if spare != 0 {
            (spare.trailing_zeros(), false)
        } else {
            (RDX, d != RDX)
        };
        self.mov(A, n);
        if save {
            self.push(RDX);
        }
        let repeat = |v: u64| (v & if w != 0 { u64::MAX } else { u32::MAX as u64 }) as i64;
        let shifted = |c: &mut Self, by: u64| {
            c.mov(B, A);
            c.rr(w, 0xc1, 5, B);
            c.e(by, 1);
        };
        shifted(self, 1);
        self.movi(c, repeat(0x5555_5555_5555_5555));
        self.rr(w, 0x21, c, B);
        self.rr(w, 0x29, B, A);
        shifted(self, 2);
        self.movi(c, repeat(0x3333_3333_3333_3333));
        self.rr(w, 0x21, c, B);
        self.rr(w, 0x21, c, A);
        self.rr(w, 0x01, B, A);
        shifted(self, 4);
        self.rr(w, 0x01, B, A);
        self.movi(c, repeat(0x0f0f_0f0f_0f0f_0f0f));
        self.rr(w, 0x21, c, A);
        self.movi(c, repeat(0x0101_0101_0101_0101));
        self.rr(w, IMUL, A, c);
        self.rr(w, 0xc1, 5, A);
        self.e(if w != 0 { 56 } else { 24 }, 1);
        if save {
            self.pop(RDX);
        }
        self.mov(d, A);
    }
    #[inline]
    fn rr(&mut self, f: u32, op: u32, r: u32, m: u32) {
        self.head(f, op, 0xc0 | m & 7, r, 0, m);
    }
    /// Memory operand [b + off], with an index if `x` is not rsp: [b + x << s + off].
    #[allow(clippy::too_many_arguments)]
    fn rmx(&mut self, f: u32, op: u32, r: u32, b: u32, x: u32, s: u32, off: i32) {
        let (md, n) = if off == 0 && b & 7 != 5 {
            (0, 0)
        } else if fits8(off) {
            (0x40, 1)
        } else {
            (0x80, 4)
        };
        if b & 7 == 4 || x != RSP {
            self.head(f, op, md | 4, r, if x == RSP { 0 } else { x }, b);
            self.e(((x & 7) << 3 | b & 7 | s << 6) as u64, 1);
        } else {
            self.head(f, op, md | b & 7, r, 0, b);
        }
        self.e(off as u32 as u64, n);
    }
    #[inline]
    pub fn rm(&mut self, f: u32, op: u32, r: u32, b: u32, off: i32) {
        self.rmx(f, op, r, b, RSP, 0, off)
    }
    /// `rr` for an instruction on vectors or floats, which may have to be in the form of AVX (`Cg::vex`). What works on
    /// general registers does not ask for that: it is most of all code.
    fn xr(&mut self, f: u32, op: u32, r: u32, m: u32) {
        if !(self.vex && self.as_vex(opcode(f, op), Operands::registers(r, m))) {
            self.rr(f, op, r, m);
        }
    }
    /// `rmx` for such a one.
    #[allow(clippy::too_many_arguments)]
    fn xmx(&mut self, f: u32, op: u32, r: u32, b: u32, x: u32, s: u32, off: i32) {
        if !(self.vex && self.vex_memory(opcode(f, op), r, b, x, s, off)) {
            self.rmx(f, op, r, b, x, s, off);
        }
    }
    pub fn xm(&mut self, f: u32, op: u32, r: u32, b: u32, off: i32) {
        self.xmx(f, op, r, b, RSP, 0, off)
    }
    #[cold]
    fn vex_memory(&mut self, o: Opcode, r: u32, b: u32, x: u32, s: u32, off: i32) -> bool {
        let (mode, len) = match off {
            0 if b & 7 != 5 => (0, 0),
            _ if fits8(off) => (0x40, 1),
            _ => (0x80, 4),
        };
        let indexed = b & 7 == RSP || x != RSP;
        let low = if indexed { 4 } else { b & 7 };
        let at = Operands { mode: (mode | low) as u8, reg: r, index: if x == RSP { 0 } else { x }, base: b };
        if !self.as_vex(o, at) {
            return false;
        }
        if indexed {
            self.e(((x & 7) << 3 | b & 7 | s << 6) as u64, 1);
        }
        self.e(off as u32 as u64, len);
        true
    }
    /// ALU operation `o` (0 add, 1 or, 4 and, 5 sub, 6 xor, 7 cmp) on `d`, for kind `k`; in 8 and 16 bits only if
    /// `narrow`.
    fn alu(&mut self, o: u32, k: u8, narrow: bool, d: u32, s: Src) {
        let (f, byte) = if !narrow || k & 3 > 1 {
            (wd(k), 0)
        } else if k & 3 == 1 {
            (P16, 0)
        } else {
            (P8, 1)
        };
        match s {
            Src::R(r) => self.rr(f, (o << 3 | 1) - byte, r, d),
            Src::M(off) => self.rm(f, (o << 3 | 3) - byte, d, RSP, off),
            Src::I(v) if byte != 0 => {
                self.rr(f, 0x80, o, d);
                self.e(v as u8 as u64, 1);
            }
            Src::I(v) => {
                let v = if f == P16 { v as i16 as i32 } else { v };
                if fits8(v) {
                    self.rr(f, 0x83, o, d);
                    self.e(v as u8 as u64, 1);
                } else {
                    self.rr(f, 0x81, o, d);
                    self.e(v as u32 as u64, if f == P16 { 2 } else { 4 });
                }
            }
        }
    }
    /// Operand `r` as an ALU instruction of kind `k` takes it; scratch `s`.
    fn src(&mut self, b: &Ir, r: Ref, k: u8, s: u32) -> Src {
        if let Some(v) = b.cval(r) {
            if v as i32 as i64 == v || k & 3 == 2 {
                return Src::I(v as i32);
            }
        }
        // Not a temporary in a slot: that slot is free from here on, and the destination may spill into it.
        if rk(r) == LOC && k & 3 > 1 {
            let h = self.home[ri(r)];
            if h < 0 && self.kinds[ri(r)] & 3 >= k & 3 {
                return Src::M(!h);
            }
        }
        Src::R(self.reg(b, r, s))
    }
    /// d = n o s, in two-operand form. rax is free unless it is n.
    fn three(&mut self, o: u32, k: u8, narrow: bool, d: u32, n: u32, s: Src) {
        if let Src::R(m) = s {
            if m == d && m != n {
                if o != 5 {
                    return self.alu(o, k, narrow, d, Src::R(n));
                }
                self.mov(A, n);
                self.alu(o, k, narrow, A, s);
                return self.mov(d, A); // leaves the flags alone
            }
        }
        self.mov(d, n);
        self.alu(o, k, narrow, d, s);
    }
    fn cc(op_: u8, k: u8) -> u32 {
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
    fn cmp(&mut self, b: &Ir, k: u8, x: Ref, y: Ref) {
        let n = self.reg(b, x, A);
        match self.src(b, y, k, B) {
            Src::I(0) => self.rr(wd(k), 0x85, n, n),
            s => self.alu(7, k, false, n, s),
        }
    }
    /// Between or into vector registers.
    #[cold]
    fn vmov(&mut self, d: u32, s: u32) {
        match (d > 31, s > 31) {
            (true, true) => self.vv(0, 0x280f, d, s),
            (true, _) => self.xr(P16 | W, 0x6e0f, d & 31, s),
            _ => self.xr(P16 | W, 0x7e0f, s & 31, d),
        }
    }
    fn vv(&mut self, f: u32, op: u32, d: u32, s: u32) {
        self.xr(f, op, d & 31, s & 31);
    }
    fn fcmp(&mut self, b: &Ir, k: u8, c: Inst) -> u32 {
        // `<` as `>` the other way round: only those are false for NaN by one flag.
        let sw = matches!(c.op, op::LT | op::LE);
        let n = self.freg(b, c.a, XA);
        let m = self.freg(b, c.b, XB);
        let (n, m) = if sw { (m, n) } else { (n, m) };
        self.vv(if k & 3 == 3 { P16 } else { 0 }, 0x2e0f, n, m);
        match c.op {
            op::EQ => EQ,
            op::NE => NE,
            op::LT | op::GT => HI,
            _ => HS,
        }
    }
    /// A short jump whose distance `land` fills in.
    fn hop(&mut self, cc: u32) -> usize {
        self.e(if cc == 16 { 0xeb } else { 0x70 | cc as u64 }, 2);
        self.code.n
    }
    fn land(&mut self, at: usize) {
        let l = self.code.n - at;
        debug_assert!(l < 128);
        unsafe {
            *self.code.p.add(at - 1) = l as u8;
        }
    }
    /// Steps whose operands or result are floats of kind `k`.
    #[inline(never)]
    fn fvalue(&mut self, b: &Ir, i: usize, k: u8) {
        let ins = b.insts[i];
        let f = fp(k);
        if ins.op == op::FCONST {
            let v = b.cval(if k == KF32 { ins.b } else { ins.a }).unwrap();
            let d = self.fdst(b, i);
            self.movi(d, v);
            return self.ffin(b, i, d);
        }
        if ins.op == op::BITS {
            let n = self.ireg(b, ins.a, A);
            let d = self.fdst(b, i);
            self.xr(P16 | (k & 3 == 3) as u32 * W, 0x6e0f, d & 31, n);
            return self.ffin(b, i, d);
        }
        let n = self.freg(b, ins.a, XA);
        if ins.op == op::UN {
            if ins.b == un::SQRT {
                let d = self.fdst(b, i);
                self.vv(f, 0x510f, d, n);
                return self.ffin(b, i, d);
            }
            debug_assert_eq!(ins.b, un::ABS);
            self.movi(XB, i64::MAX >> if k == KF32 { 32 } else { 0 });
            let d = self.fdst(b, i);
            self.float_op(0, 0x540f, d, n, XB);
            return self.ffin(b, i, d);
        }
        if ins.op == op::NEG {
            self.movi(XB, 1 << ((8 << (k & 3)) - 1));
            let d = self.fdst(b, i);
            self.float_op(0, 0x570f, d, n, XB);
            return self.ffin(b, i, d);
        }
        let m = self.freg(b, ins.b, XB);
        if (op::EQ..=op::GE).contains(&ins.op) {
            let (n, m) = if matches!(ins.op, op::GT | op::GE) {
                (m, n)
            } else {
                (n, m)
            };
            let t = if m == XA {
                self.mov(XB, n);
                XB
            } else {
                self.mov(XA, n);
                XA
            };
            self.vv(f, 0xc20f, t, m);
            self.e(
                match ins.op {
                    op::EQ => 0,
                    op::NE => 4,
                    op::LT | op::GT => 1,
                    _ => 2,
                },
                1,
            );
            let d = self.dst(b, i);
            self.xr(P16, 0x7e0f, t & 31, d);
            self.alu(4, 10, false, d, Src::I(1));
            return self.fin(b, i, d);
        }
        let o = match ins.op {
            op::ADD => 0x580f,
            op::MUL => 0x590f,
            op::SUB => 0x5c0f,
            op::DIV => 0x5e0f,
            o => unreachable!("op {o} of floats"),
        };
        let d = self.fdst(b, i);
        if self.can(isa::AVX) {
            self.float_op(f, o, d, n, m);
        } else if d == m && d != n {
            if o < 0x5a00 {
                self.vv(f, o, d, n);
            } else {
                self.mov(XA, n);
                self.vv(f, o, XA, m);
                self.mov(d, XA);
            }
        } else {
            self.mov(d, n);
            self.vv(f, o, d, m);
        }
        self.ffin(b, i, d);
    }
    #[inline(never)]
    fn fcast(&mut self, b: &Ir, i: usize, from: u8, to: u8) {
        let x = b.insts[i].a;
        if from & FL == 0 {
            let n = self.ireg(b, x, A);
            let d = self.fdst(b, i);
            let f = fp(to) | (from & 3 == 3 || from & 7 == 2) as u32;
            self.vv(0, 0x570f, d, d); // it keeps the upper bits, so it would wait for them
            if from & 7 == 3 {
                // Halved, with the lost bit kept for rounding.
                self.mov(A, n);
                self.rr(W, 0x85, A, A);
                let big = self.hop(S);
                self.xr(f, 0x2a0f, d & 31, A);
                let end = self.hop(16);
                self.land(big);
                self.mov(B, A);
                self.shr(A, 1);
                self.alu(4, 10, false, B, Src::I(1));
                self.alu(1, KPTR, false, A, Src::R(B));
                self.xr(f, 0x2a0f, d & 31, A);
                self.vv(fp(to), 0x580f, d, d);
                self.land(end);
            } else {
                self.xr(f, 0x2a0f, d & 31, n);
            }
            return self.ffin(b, i, d);
        }
        let n = self.freg(b, x, XA);
        if to & FL != 0 {
            let d = self.fdst(b, i);
            if from == to {
                self.mov(d, n);
            } else {
                self.vv(fp(from), 0x5a0f, d, n);
            }
            return self.ffin(b, i, d);
        }
        // What is out of range becomes the nearest value that is not, NaN 0.
        if from == KF32 {
            self.vv(F3, 0x5a0f, XA, n);
        } else {
            self.mov(XA, n);
        }
        match to & 7 {
            3 => {
                self.movi(XB, 0x43e0_0000_0000_0000);
                self.vv(P16, 0x2e0f, XA, XB);
                let big = self.hop(HS);
                self.xr(F2 | W, 0x2c0f, A, XA & 31);
                self.rr(W, 0x85, A, A);
                let e1 = self.hop(NS);
                self.movi(A, 0);
                let e2 = self.hop(16);
                self.land(big);
                self.vv(F2, 0x5c0f, XA, XB);
                self.xr(F2 | W, 0x2c0f, A, XA & 31);
                self.rr(W, 0xba0f, 7, A);
                self.e(63, 1); // btc: the bit was set if it was too large
                let e3 = self.hop(HS);
                self.movi(A, -1);
                for e in [e1, e2, e3] {
                    self.land(e);
                }
            }
            7 => {
                self.xr(F2 | W, 0x2c0f, A, XA & 31);
                self.alu(7, KPTR, false, A, Src::I(1));
                let e1 = self.hop(1); // no overflow: not the smallest
                self.vv(0, 0x570f, XB, XB);
                self.vv(P16, 0x2e0f, XA, XB);
                self.e(0xb8, 5); // mov eax, 0 with the flags kept
                let e2 = self.hop(P);
                self.movi(A, i64::MIN);
                let e3 = self.hop(LO);
                self.movi(A, i64::MAX);
                for e in [e1, e2, e3] {
                    self.land(e);
                }
            }
            t => {
                let bits = 8 << (t & 3);
                let (lo, hi) = if t & 4 != 0 {
                    (-(1i64 << (bits - 1)), (1i64 << (bits - 1)) - 1)
                } else {
                    (0, (1i64 << bits) - 1)
                };
                self.mov(XB, XA);
                self.vv(F2, 0xc20f, XB, XB);
                self.e(7, 1);
                self.vv(0, 0x540f, XA, XB); // not NaN
                self.movi(XB, (lo as f64).to_bits() as i64);
                self.vv(F2, 0x5f0f, XA, XB);
                self.movi(XB, (hi as f64).to_bits() as i64);
                self.vv(F2, 0x5d0f, XA, XB);
                self.xr(F2 | W, 0x2c0f, A, XA & 31);
            }
        }
        let d = self.dst(b, i);
        if to & 3 != 3 {
            self.rr(0, 0x89, A, d);
        } else {
            self.mov(d, A);
        }
        self.fin(b, i, d);
    }
    /// Shifts rax, in the way `o`, by the low bits of register `m`.
    fn by_cl(&mut self, o: u32, k: u8, m: u32) {
        if m == RCX {
            self.rr(wd(k), 0xd3, o, A);
        } else if m == B {
            self.rr(W, 0x87, RCX, B);
            self.rr(wd(k), 0xd3, o, A);
            self.rr(W, 0x87, RCX, B);
        } else {
            self.mov(B, RCX);
            self.mov(RCX, m);
            self.rr(wd(k), 0xd3, o, A);
            self.mov(RCX, B);
        }
    }
    /// Prefix and step to the opcode for bytes, for register `r` of kind `k`.
    fn locked(k: u8, r: u32) -> (u32, u32) {
        match k & 3 {
            0 => (if r > 3 { P8 } else { 0 }, 1),
            1 => (P16, 0),
            s => (s as u32 & 1, 0),
        }
    }
    fn trap_if(&mut self, cc: u32) {
        self.jcc(cc);
        let at = self.code.n as u32 - 4;
        self.cold_at(at);
    }
    fn jcc(&mut self, cc: u32) {
        self.e((0x800f | cc << 8) as u64, 6);
    }
    /// Jump to a label, short if it is known to be near. `cc` 16: always.
    fn to_label(&mut self, b: &Ir, l: u32, cc: u32) {
        let l = Self::label(b, l);
        let t = self.labpos[l as usize];
        if t != u32::MAX {
            let d = t as i32 - self.code.n as i32 - 2;
            if fits8(d) {
                self.e((if cc == 16 { 0xeb } else { 0x70 | cc } | (d as u8 as u32) << 8) as u64, 2);
                return self.back(l);
            }
        }
        if cc == 16 {
            self.e(0xe9, 5);
        } else {
            self.jcc(cc);
        }
        self.fix.push((self.code.n as u32 - 4, l));
    }
    /// Brings the low bits of `n` into the form that registers keep values of kind `k` (8 or 16 bits) in.
    fn ext(&mut self, d: u32, n: u32, k: u8) {
        let byte = k & 3 == 0;
        self.rr(if byte && n > 3 { P8 } else { 0 }, if k & 4 != 0 { MOVSX } else { MOVZX } | (!byte as u32) << 8, d, n);
    }
    /// Bytes below the saved registers: keeps the stack aligned for calls.
    fn adj(&self) -> u32 {
        if self.leaf && self.aligns < 16 {
            self.frame
        } else {
            self.frame + if self.saved.count_ones() & 1 == 0 { 8 } else { 0 }
        }
    }
    /// Does something still need register `r`, though the operands of this instruction are read?
    fn used(&self, r: u32) -> bool {
        if self.leaf && self.extra >> r & 1 == 0 {
            self.busy >> r & 1 != 0
        } else {
            self.free >> r & 1 == 0
        }
    }
    fn push(&mut self, r: u32) {
        if r > 7 {
            self.e((0x5041 | (r & 7) << 8) as u64, 2)
        } else {
            self.e((0x50 | r) as u64, 1)
        }
    }
    fn pop(&mut self, r: u32) {
        if r > 7 {
            self.e((0x5841 | (r & 7) << 8) as u64, 2)
        } else {
            self.e((0x58 | r) as u64, 1)
        }
    }
    /// Shifts the whole register: 4 left, 5 right, 7 right with the sign.
    fn sh(&mut self, o: u32, r: u32, n: u32) {
        if n != 0 {
            self.rr(W, 0xc1, o, r);
            self.e(n as u64, 1);
        }
    }
    /// `d` = `n` * `v` by `lea` and a shift, which take a cycle each and a multiplication three: for 1, 3, 5, 9 and
    /// those times a power of two.
    fn times(&mut self, w: u32, d: u32, n: u32, v: i64) -> bool {
        if v <= 0 || v > i32::MAX as i64 {
            return false;
        }
        let (e, m) = (v.trailing_zeros(), v >> v.trailing_zeros());
        match m {
            1 => self.mov(d, n),
            3 | 5 | 9 => self.rmx(w, LEA, d, n, n, (m - 1).trailing_zeros(), 0),
            _ => return false,
        }
        if e != 0 {
            self.rr(w, 0xc1, 4, d);
            self.e(e as u64, 1);
        }
        true
    }
    /// Divides by the constant `v`, without a division if it can: works on 64 bits, in rax and r11.
    fn div_by(&mut self, b: &Ir, i: usize, k: u8, v: i64) -> bool {
        let (ins, bits, sg) = (b.insts[i], 8u32 << (k & 3), k & 4 != 0);
        let (rem, d) = (
            ins.op == op::REM,
            if sg {
                v.unsigned_abs()
            } else {
                v as u64 & u64::MAX >> (64 - bits)
            },
        );
        if d < 2 || rem && bits == 64 && d > i32::MAX as u64 {
            return false;
        }
        let m = if d.is_power_of_two() {
            if !sg {
                return false;
            }
            None
        } else if sg {
            let (m, s) = smagic(d, bits.max(32));
            Some((m as u128, s))
        } else {
            let m = magic(d, bits);
            if m.is_none() {
                return false;
            }
            m
        };
        let x = self.reg(b, ins.a, A);
        if bits == 64 {
            self.mov(B, x);
        } else if sg {
            self.rr(W, 0x63, B, x);
        } else {
            self.rr(0, 0x89, x, B);
        }
        let n = if sg { bits.max(32) } else { bits };
        match m {
            None => {
                let p = d.trailing_zeros();
                self.mov(A, B);
                self.sh(7, A, 63);
                self.sh(5, A, 64 - p);
                self.alu(0, KPTR, false, A, Src::R(B));
                self.sh(7, A, p);
            }
            Some((m, s)) => {
                let (low, more) = ((m & ((1 << n) - 1)) as u64, m >> n != 0);
                if n == 64 {
                    let save = self.used(RDX);
                    if save {
                        self.push(RDX);
                    }
                    self.movi(A, low as i64);
                    self.rr(W, 0xf7, if sg { 5 } else { 4 }, B);
                    self.mov(A, RDX);
                    if save {
                        self.pop(RDX);
                    }
                    // As a signed factor it is less by 2^64.
                    if sg && low >> 63 != 0 {
                        self.alu(0, KPTR, false, A, Src::R(B));
                    }
                } else if low >> 31 == 0 {
                    self.rr(W, 0x69, A, B);
                    self.e(low, 4);
                } else {
                    self.movi(A, low as i64);
                    self.rr(W, IMUL, A, B);
                }
                if more {
                    // (x - h) / 2 + h, since the sum of x and h may have a bit too many.
                    if n < 64 {
                        self.sh(5, A, n);
                    }
                    let keep = rem && (x == A || x == RDX);
                    if keep {
                        self.push(B);
                    }
                    self.alu(5, KPTR, false, B, Src::R(A));
                    self.sh(5, B, 1);
                    self.alu(0, KPTR, false, A, Src::R(B));
                    self.sh(5, A, s - 1);
                    if keep {
                        self.pop(B);
                    } else if rem {
                        self.mov(B, x);
                    }
                } else {
                    self.sh(if sg { 7 } else { 5 }, A, if n < 64 { n + s } else { s });
                }
                if sg {
                    self.rr(W, 0xba0f, 4, B);
                    self.e(63, 1);
                    self.rr(W, 0x83, 2, A);
                    self.e(0, 1);
                } // bt r11, 63; adc rax, 0
            }
        }
        let small = k & 3 < 3;
        if rem {
            if m.is_none() {
                self.sh(4, A, d.trailing_zeros());
            } else {
                self.rr(if small { 0 } else { W }, 0x69, A, A);
                self.e(d as u32 as u64, 4);
            }
            self.alu(5, KPTR, false, B, Src::R(A));
        } else if v < 0 && sg {
            self.rr(W, 0xf7, 3, A);
        }
        let r = if rem { B } else { A };
        let d = self.dst(b, i);
        if small {
            self.rr(0, 0x89, r, d);
        } else {
            self.mov(d, r);
        }
        self.fin(b, i, d);
        true
    }
    fn div(&mut self, b: &Ir, i: usize, k: u8, fast: bool) {
        let ins = b.insts[i];
        let (x, y, rem, sg, s) = (ins.a, ins.b, ins.op == op::REM, k & 4 != 0, wd(k));
        let cy = b.cval(y);
        if let (Some(v), false) = (cy, sg) {
            if v > 0 && (v as u64).is_power_of_two() {
                let n = self.reg(b, x, A);
                if rem && v as u64 > 1 << 31 {
                    self.movi(B, v - 1);
                    let d = self.dst(b, i);
                    self.three(4, k, false, d, n, Src::R(B));
                    return self.fin(b, i, d);
                }
                let d = self.dst(b, i);
                if rem {
                    self.three(4, k, false, d, n, Src::I((v - 1) as i32));
                } else {
                    self.mov(d, n);
                    if v != 1 {
                        self.rr(s, 0xc1, 5, d);
                        self.e(v.trailing_zeros() as u64, 1);
                    }
                }
                return self.fin(b, i, d);
            }
        }
        if let (Some(v), true) = (cy, fast) {
            if self.div_by(b, i, k, v) {
                return;
            }
        }
        let n = self.reg(b, x, A);
        let mut m = self.reg(b, y, B);
        if cy.is_none() || cy == Some(0) {
            self.rr(s, 0x85, m, m);
            self.cur |= BY0;
            self.trap_if(EQ);
            self.cur &= !BY0;
        }
        self.mov(A, n);
        if sg && (cy.is_none() || cy == Some(-1)) {
            // Overflow iff m == -1 and n == MIN.
            self.alu(7, k, false, m, Src::I(-1));
            self.e(0x75, 2); // jne over the test
            let at = self.code.n;
            if s != 0 {
                self.push(A);
                self.rr(W, 0xf7, 3, A);
                self.pop(A);
                self.trap_if(O);
            } else {
                self.alu(7, k, false, A, Src::I(wrap(1 << ((8 << (k & 3)) - 1), k) as i32));
                self.trap_if(EQ);
            }
            let l = (self.code.n - at) as u8;
            unsafe {
                *self.code.p.add(at - 1) = l;
            }
        }
        let save = self.used(RDX);
        if m == RDX {
            self.mov(B, RDX);
            m = B;
        }
        if save {
            self.push(RDX);
        }
        if sg {
            self.e(if s != 0 { 0x9948 } else { 0x99 }, 1 + s as usize);
        } else {
            self.rr(0, 0x31, RDX, RDX);
        }
        self.rr(s, 0xf7, if sg { 7 } else { 6 }, m);
        if rem {
            self.mov(A, RDX);
        }
        if save {
            self.pop(RDX);
        }
        let d = self.dst(b, i);
        self.mov(d, A);
        self.fin(b, i, d);
    }
    /// Copies (or fills with xmm0) all whole blocks of 16 of `bytes`. Leaves `d` and `s` as they are.
    fn blocks(&mut self, d: u32, doff: i32, s: Option<(u32, i32)>, bytes: u32) {
        let n = (bytes & !15) as i32;
        // An index that counts up to zero.
        let x = [A, B, RCX]
            .into_iter()
            .find(|r| *r != d && s.is_none_or(|s| s.0 != *r))
            .unwrap();
        if x == RCX {
            self.push(RCX);
        }
        self.movi(x, -(n as i64));
        let top = self.code.n;
        if let Some((s, o)) = s {
            self.xmx(0, MOVUPS, 0, s, x, 0, o + n);
        }
        self.xmx(0, MOVUPS + 0x100, 0, d, x, 0, doff + n);
        self.alu(0, KPTR, false, x, Src::I(16));
        self.e((0x75 | ((top as i32 - self.code.n as i32 - 2) as u8 as u32) << 8) as u64, 2);
        if x == RCX {
            self.pop(RCX);
        }
    }
}
impl Emit for Cg<X64> {
    fn link(
        g: &G,
        cgs: &[Self],
        _: &[crate::link::Batch],
        fnpos: &crate::util::VArr<crate::link::FnPlace, FnId>,
        o: crate::link::Order,
        threads: usize,
    ) -> (*mut u8, usize) {
        crate::elf::link(g, cgs, fnpos, o, threads)
    }
    const TEMPS: u64 = 0b111 << 8;
    const EXTRA: u64 = 1 << RDI | 1 << RSI | 1 << RDX | 1 << RCX;
    const LAST: u64 = 1 << RDX;
    const ARGS: u64 = 1 << RDI | 1 << RSI | 1 << RDX | 1 << RCX | 3 << 8;
    const NARG: usize = 6;
    const LEAF: u64 = 0xff;
    const LOCALS: u64 = 0;
    const CALLEE: u64 = 1 << 3 | 1 << 5 | 0xf << 12; // rbx, rbp, r12-r15
    const FA: u32 = XA;
    const FB: u32 = XB;
    const FTEMPS: u64 = 0x3f << 34;
    const FLOCALS: u64 = 0xff << 40;
    const FCALLEE: u64 = 0;
    const HAS_ZR: bool = false;
    const ZR: u32 = 99;
    const SP: u32 = RSP;
    const A: u32 = A;
    const B: u32 = B;
    const SRET: u32 = RAX;
    const R0: u32 = RAX;
    const R1: u32 = RDX;
    const KEEP: [u32; 3] = [3, 5, 12];
    #[inline(always)]
    fn arg(i: usize) -> u32 {
        const L: [u8; 8] = [7, 6, 2, 1, 8, 9, 4, 4];
        L[i] as u32
    } // rsp is never free
    #[inline(always)]
    fn temps(&self) -> u64 {
        if self.leaf {
            Self::TEMPS & !self.busy
        } else {
            Self::TEMPS
        }
    }
    /// Changes the flags if `v` is 0.
    fn movi(&mut self, r: u32, v: i64) {
        if r > 31 {
            return if v == 0 {
                self.vv(0, 0x570f, r, r)
            } else {
                self.movi(A, v);
                self.vmov(r, A)
            };
        }
        if v == 0 {
            return self.rr(0, 0x31, r, r);
        }
        if v as u32 as i64 == v {
            let x = (0xb8 | r as u64 & 7) | (v as u64) << 8;
            return if r > 7 { self.e(x << 8 | 0x41, 6) } else { self.e(x, 5) };
        }
        if v as i32 as i64 == v {
            self.rr(W, 0xc7, 0, r);
            return self.e(v as u32 as u64, 4);
        }
        self.e((0xb848 | r >> 3 | (r & 7) << 8) as u64, 2);
        self.e(v as u64, 8);
    }
    #[inline]
    fn mov(&mut self, d: u32, s: u32) {
        if d != s {
            if (d | s) > 31 {
                return self.vmov(d, s);
            }
            self.rr(W, 0x89, s, d);
        }
    }
    fn or(&mut self, d: u32, s: u32) {
        self.rr(W, 0x09, s, d);
    }
    fn mix(&mut self, d: u32, s: u32) {
        for (o, n) in [(0, 0), (1, 7), (5, 12)] {
            if n != 0 {
                self.rr(W, 0xc1, o, s);
                self.e(n, 1);
            }
            self.rr(W, 0x31, s, d);
        }
    }
    /// Leaves the flags alone.
    fn addi(&mut self, d: u32, n: u32, v: i64) {
        if v == 0 {
            return self.mov(d, n);
        }
        if v as i32 as i64 != v {
            fail(0, "offset too large");
        }
        self.rm(W, LEA, d, n, v as i32);
    }
    #[inline]
    fn mem(&mut self, store: bool, k: u8, r: u32, n: u32, off: i32) {
        self.memx(store, k, r, n, None, off)
    }
    fn fits(&self, k: u8, v: i64) -> bool {
        k & 3 != 3 || v as i32 as i64 == v
    }
    fn store_i(&mut self, k: u8, v: i64, n: u32, ix: Option<(u32, u32)>, off: i32) {
        let (x, s) = ix.unwrap_or((RSP, 0));
        let (f, op, l) = match k & 3 {
            0 => (0, 0xc6, 1),
            1 => (P16, 0xc7, 2),
            l => (if l == 3 { W } else { 0 }, 0xc7, 4),
        };
        self.rmx(f, op, 0, n, x, s, off);
        self.e(v as u64 & (1 << (8 * l)) - 1, l);
    }
    fn memx(&mut self, store: bool, k: u8, r: u32, n: u32, ix: Option<(u32, u32)>, off: i32) {
        let (x, s) = ix.unwrap_or((RSP, 0));
        if r > 31 {
            return self.xmx(fp(k), if store { 0x110f } else { 0x100f }, r & 31, n, x, s, off);
        }
        let (f, op) = match (store, k & 3) {
            (true, 0) => (if r > 3 { P8 } else { 0 }, 0x88),
            (true, 1) => (P16, 0x89),
            (true, l) => (l as u32 & 1, 0x89),
            (_, 3) => (W, 0x8b),
            (_, 2) => (0, 0x8b),
            (_, l) => (0, if k & 4 != 0 { MOVSX } else { MOVZX } | (l as u32) << 8),
        };
        self.rmx(f, op, r, n, x, s, off);
    }
    fn wide(&mut self, store: bool, lg: u8, v: u32, n: u32, off: i32) {
        if lg == 4 {
            return self.xm(0, if store { MOVUPS + 0x100 } else { MOVUPS }, v, n, off);
        }
        // vmovups, of `v` below 8: VEX or EVEX, the opcode, and always four bytes of offset.
        let b = if n > 7 { 0xc1u64 } else { 0xe1 } | if lg == 6 { 0x10 } else { 0 };
        if lg == 5 {
            self.e(0xc4 | b << 8 | 0x7c << 16, 3);
        } else {
            self.e(0x62 | b << 8 | 0x7c << 16 | 0x48 << 24, 4);
        }
        self.e(0x10 | store as u64, 1);
        self.e((0x80 | v << 3 | n & 7) as u64, 1);
        if n & 7 == 4 {
            self.e(0x24, 1);
        }
        self.e(off as u32 as u64, 4);
    }
    fn copy(&mut self, d: u32, doff: i32, s: u32, soff: i32, size: u32) {
        let go = |c: &mut Self, lg: u32, at: i32| {
            let (load, store, f, g) = match lg {
                4 => (MOVUPS, MOVUPS + 0x100, 0, 0),
                3 => (0x7e0f, 0xd60f, F3, P16),
                _ => (0x6e0f, 0x7e0f, P16, P16),
            };
            c.xm(f, load, 0, s, soff + at);
            c.xm(g, store, 0, d, doff + at);
        };
        let n = size as i32;
        if (16..=32).contains(&n) {
            // Not 16 at a time: what was just written in smaller pieces could then not be forwarded from the store
            // buffer.
            for i in 0..n / 8 {
                go(self, 3, i * 8);
            }
            if n & 7 != 0 {
                go(self, 3, n - 8);
            }
        } else if n > 32 {
            if n > 128 {
                self.blocks(d, doff, Some((s, soff)), size);
            } else {
                for i in 0..n / 16 {
                    go(self, 4, i * 16);
                }
            }
            if n & 15 != 0 {
                go(self, 4, n - 16);
            }
        } else if n >= 4 {
            // Two that may overlap.
            let lg = if n >= 8 { 3 } else { 2 };
            go(self, lg, 0);
            if n != 1 << lg {
                go(self, lg, n - (1 << lg));
            }
        } else if n > 0 {
            let t = [A, B, RCX].into_iter().find(|r| *r != d && *r != s).unwrap();
            if t == RCX {
                self.push(t);
            }
            if n >= 2 {
                self.mem(false, 9, t, s, soff);
                self.mem(true, 9, t, d, doff);
            }
            if n & 1 != 0 {
                self.mem(false, 8, t, s, soff + n - 1);
                self.mem(true, 8, t, d, doff + n - 1);
            }
            if t == RCX {
                self.pop(t);
            }
        }
    }
    const VECS: bool = true;
    fn vec_mem(&mut self, store: bool, r: u32, bytes: u32, n: u32, off: i32) {
        self.vmem(store, bytes, r, n, off);
    }
    fn vec_mov(&mut self, d: u32, s: u32, bytes: u32) {
        if d != s {
            if bytes == 32 {
                self.vex(L256, 1, 0x28, d, 0, s); // vmovaps
            } else {
                self.xr(0, 0x280f, d, s);
            }
        }
    }
    /// vzeroupper
    fn vec_end(&mut self) {
        self.e(0x77f8c5, 3);
    }
    fn copy16(&mut self, d: u32, doff: i32, s: u32, soff: i32) {
        self.xm(0, MOVUPS, 0, s, soff);
        self.xm(0, MOVUPS + 0x100, 0, d, doff);
    }
    fn objaddr(&mut self, r: u32, o: u32) {
        self.codeaddr(r, ROBJ | o);
    }
    fn codeaddr(&mut self, r: u32, target: u32) {
        self.head(W, LEA, 5, r, 0, 0);
        self.relocs.push(Reloc { at: self.code.n as u32, target });
        self.e(0, 4);
    }
    // mov r, fs:[0]; lea r, [r + n], where the linker writes n.
    fn threadaddr(&mut self, r: u32, o: u32) {
        let (low, high) = (r as u64 & 7, r as u64 >> 3);
        self.e(0x2504_8b48_64 | high << 10 | low << 27, 5);
        self.e(0, 4);
        self.e(0x80_8d48 | high << 2 | high | low << 19 | low << 16, 3);
        if low == 4 {
            self.e(0x24, 1);
        }
        self.relocs.push(Reloc { at: self.code.n as u32, target: ROBJ | o });
        self.e(0, 4);
    }
    fn jump(&mut self, b: &Ir, l: u32) {
        self.to_label(b, l, 16);
    }
    fn branch(&mut self, g: &G, b: &Ir, ins: Inst) {
        let f = (ins.op == op::BRF) as u32;
        if rk(ins.a) == TMP && b.insts[ri(ins.a)].x == FUSED {
            let c = b.insts[ri(ins.a)];
            if c.op == op::ISVAR {
                return self.branch_variant(g, b, c, ins);
            }
            let k = self.k(g, b, c.ty);
            if k & FL != 0 {
                let cc = self.fcmp(b, k, c) ^ f;
                // Equal is what is also not unordered.
                if cc == EQ {
                    let at = self.hop(P);
                    self.to_label(b, ins.b, cc);
                    self.land(at);
                } else {
                    self.to_label(b, ins.b, cc);
                    if cc == NE {
                        self.to_label(b, ins.b, P);
                    }
                }
                return;
            }
            self.cmp(b, k, c.a, c.b);
            self.to_label(b, ins.b, Self::cc(c.op, k) ^ f);
        } else {
            let r = self.reg(b, ins.a, A);
            self.rr(0, 0x85, r, r);
            self.to_label(b, ins.b, NE ^ f);
        }
    }
    fn test(&mut self, g: &G, b: &Ir, a: Ref) -> Result<bool, u32> {
        // `a` may be a local, whose number says nothing about instructions.
        if rk(a) != TMP || b.insts[ri(a)].x != FUSED {
            let r = self.reg(b, a, A);
            self.rr(0, 0x85, r, r);
            return Err(NE);
        }
        let c = b.insts[ri(a)];
        if c.op == op::ISVAR {
            return self.on_variant(g, b, c);
        }
        let k = self.k(g, b, c.ty);
        self.cmp(b, k, c.a, c.b);
        Err(Self::cc(c.op, k))
    }
    fn pick(&mut self, d: u32, s: u32, cc: u32) {
        self.rr(W, 0x400f | cc << 8, d, s);
    }
    fn set_const(&mut self, d: u32, v: i64) {
        if v != 0 {
            return self.movi(d, v);
        }
        self.rr(0, 0xc7, 0, d);
        self.e(0, 4);
    }
    fn nops(&mut self, mut n: u32) {
        const NOPS: [u64; 8] = [0x90, 0x9066, 0x1f0f, 0x40_1f0f, 0x44_1f0f, 0x44_1f0f66, 0x80_1f0f, 0x84_1f0f];
        while n > 8 {
            self.e(0x66, 1);
            self.e(NOPS[7], 8);
            n = n.saturating_sub(9);
        }
        if n != 0 {
            self.e(NOPS[n as usize - 1], n as usize);
        }
    }
    fn jump_end(&mut self) {
        self.e(0xe9, 5);
        self.rets.push(self.code.n as u32 - 4);
    }
    fn halt(&mut self) {
        self.e(0x0b0f, 2);
    } // ud2
    fn jump_cold(&mut self) {
        self.trap();
        self.site(Site { at: 0, i: self.cur, x: self.opnds.0, y: self.opnds.1 });
    }
    // Bits 0 to 5: rbx, rbp, r12 to r15 are saved, in this order from the return address down; 6: rbp points to the
    // last of them; then the room below in units of 8 bytes. The code around does not matter: a panic only starts at
    // calls.
    fn word(&self) -> u32 {
        let s = self.saved as u32;
        s >> 3 & 1 | s >> 4 & 2 | s >> 10 & 0x3c | (self.over() as u32) << 6 | self.adj().min((1 << 27) - 8) / 8 << 7
    }
    fn glue_word(n: u32, room: u32) -> u32 {
        if n == 2 {
            3 | (room / 8 + 1) << 7
        } else {
            7 | room / 8 << 7
        }
    }
    fn up(&self) -> Option<u32> {
        Some(if self.over() {
            0
        } else {
            self.adj() + self.saved.count_ones() * 8
        })
    }
    fn trap(&mut self) -> u32 {
        let at = self.code.n as u32;
        self.relocs.push(Reloc { at: at + 1, target: RPANIC });
        self.e(0xe8, 5);
        at
    }
    fn patch(&mut self, at: usize, to: u32) {
        unsafe {
            (self.code.p.add(at) as *mut i32).write_unaligned(to as i32 - at as i32 - 4);
        }
    }
    fn fence(&mut self, _: bool) {
        self.e(0xf0ae0f, 3);
    } // mfence
    fn check(&mut self, b: &Ir, ins: Inst, k: u8) {
        let n = self.reg(b, ins.a, A);
        let s = self.src(b, ins.b, k, B);
        self.opnds = (
            Opnd::Reg(n),
            match s {
                Src::I(v) => Opnd::Imm(v as i64),
                Src::R(r) => Opnd::Reg(r),
                Src::M(o) => Opnd::Slot(o),
            },
        );
        if let Src::I(0) = s {
            self.rr(wd(k), 0x85, n, n);
        } else {
            self.alu(7, k, false, n, s);
        }
        self.trap_if(match ins.op {
            op::CHKIDX => HS,
            op::CHKLE => HI,
            _ => EQ,
        });
    }
    fn enter(&mut self) {
        let mut m = self.saved;
        while m != 0 {
            let r = m.trailing_zeros();
            m &= m - 1;
            self.push(r);
        }
        let f = self.adj();
        if self.over() {
            self.mov(5, RSP);
        }
        // What is taken for the alignment comes on top.
        let more = if self.over() {
            let al = 1 << (31 - self.aligns.leading_zeros());
            if al < 4096 {
                0
            } else {
                al
            }
        } else {
            0
        };
        if f + more < 4096 {
            if f != 0 {
                self.alu(5, KPTR, false, RSP, Src::I(f as i32));
            }
        } else {
            // Every page is touched on the way down, so that a large frame does not jump over the one that guards the
            // end of the stack.
            self.mov(B, RSP);
            self.alu(5, KPTR, false, B, Src::I(((f + more) & !4095) as i32));
            // sub rsp, 4096; or qword [rsp], 0; cmp rsp, r11; jne back
            self.e(0x1000_ec8148, 7);
            self.e(0x00_240c8348, 5);
            self.e(0xdc394c, 3);
            self.e(0xef75, 2);
            if f & 4095 != 0 {
                self.alu(5, KPTR, false, RSP, Src::I((f & 4095) as i32));
            }
            if more != 0 {
                self.alu(0, KPTR, false, RSP, Src::I(more as i32));
            }
        }
        if self.over() {
            let al = 1 << (31 - self.aligns.leading_zeros());
            self.alu(4, KPTR, false, RSP, Src::I(-al));
        }
    }
    fn leave(&mut self) {
        if self.win {
            self.win_regs(false);
        }
        let f = self.adj();
        if self.over() {
            self.mov(RSP, 5);
        } else if f != 0 {
            self.alu(0, KPTR, false, RSP, Src::I(f as i32));
        }
        let mut m = self.saved;
        while m != 0 {
            let r = 63 - m.leading_zeros();
            m &= !(1 << r);
            self.pop(r);
        }
        self.e(0xc3, 1);
    }
    const KEEPSP: u64 = 1 << 5;
    fn stack_param(&self, i: usize) -> (u32, i32) {
        let up = if self.over() { 0 } else { self.adj() };
        (if self.over() { 5 } else { RSP }, (up + self.saved.count_ones() * 8 + 8) as i32 + (i as i32 - 6) * 8)
    }
    fn give(&mut self, b: &Ir, ins: Inst) {
        if ins.b == NOREF {
            let x = self.reg(b, ins.a, A);
            return self.mov(A, x);
        }
        let y = self.reg(b, ins.b, B);
        let x = self.reg(b, ins.a, A);
        if x == RDX {
            self.mov(A, x);
            self.mov(RDX, y);
        } else {
            self.mov(RDX, y);
            self.mov(A, x);
        }
    }
    fn value(&mut self, g: &G, b: &Ir, i: usize) {
        let mut ins = b.insts[i];
        let (x, y) = (ins.a, ins.b);
        let k = match ins.op {
            op::PADD | op::FIELD => {
                let off = if ins.op == op::PADD {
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
                if self.scaled(g, b, i, sz, false) {
                    return;
                }
                let mut idx = self.reg(b, y, B);
                let (n, off) = self.base(b, x, A);
                let mut s = 0;
                if matches!(sz, 1 | 2 | 4 | 8) {
                    s = sz.trailing_zeros();
                } else {
                    s = sz.trailing_zeros().min(3);
                    if !self.times(W, B, idx, sz as i64 >> s) {
                        s = 0;
                        self.rr(W, 0x69, B, idx);
                        self.e(sz as u64, 4);
                    }
                    idx = B;
                }
                let d = self.dst(b, i);
                let lazy = off != 0 && b.insts[i].x & CROSS == 0 && self.loc[i].own;
                self.rmx(W, LEA, d, n, idx, s, if lazy { 0 } else { off });
                if lazy {
                    self.loc[i] = Loc { k: Lk::Addr, own: true, r: d as u8, off };
                }
                return self.fin(b, i, d);
            }
            _ => self.k(g, b, ins.ty),
        };
        if k & FL != 0 || ins.op == op::CAST && self.k(g, b, Ty::of_bits(y)) & FL != 0 {
            if ins.op == op::CAST {
                let from = self.k(g, b, Ty::of_bits(y));
                return self.fcast(b, i, from, k);
            }
            if ins.op == op::LOAD {
                let ix = self.ix.take();
                let (n, off) = self.base(b, x, A);
                let d = self.fdst(b, i);
                self.memx(false, k, d, n, ix, off + y as i32);
                return self.ffin(b, i, d);
            }
            return self.fvalue(b, i, k);
        }
        let small = k & 3 < 2;
        let sg = k & 4 != 0;
        let nochk = b.nochk(g);
        if nochk {
            ins.op = wraps(ins.op);
        }
        match ins.op {
            op::LOAD => {
                let ix = self.ix.take();
                let (n, off) = self.base(b, x, A);
                let d = self.dst(b, i);
                self.memx(false, k, d, n, ix, off + y as i32);
                self.fin(b, i, d);
            }
            op::CAST => {
                let from = self.k(g, b, Ty::of_bits(y));
                let n = self.reg(b, x, A);
                let d = self.dst(b, i);
                let (sf, st) = (from & 3, k & 3);
                if st < 2 && (st <= sf || from & 4 != 0 && !sg) {
                    self.ext(d, n, k);
                } else if st == 3 {
                    if from & 4 != 0 && sf < 3 {
                        self.rr(W, 0x63, d, n);
                    } else {
                        self.mov(d, n);
                    }
                } else {
                    self.rr(0, 0x89, n, d);
                }
                self.fin(b, i, d);
            }
            op::EQ..=op::GE => {
                self.cmp(b, k, x, y);
                let d = self.dst(b, i);
                self.rr(0, 0x900f | Self::cc(ins.op, k) << 8, 0, A);
                self.rr(0, MOVZX, d, A);
                self.fin(b, i, d);
            }
            op::WNEG => {
                let n = self.reg(b, x, A);
                let d = self.dst(b, i);
                self.mov(d, n);
                self.rr(wd(k), 0xf7, 3, d);
                if small {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            op::NEG | op::NOT => {
                let n = self.reg(b, x, A);
                let d = self.dst(b, i);
                self.mov(d, n);
                if ins.op == op::NOT && (ins.ty == t::BOOL || ins.ty.is_local() && res(g, b.ltres, ins.ty) == t::BOOL) {
                    self.alu(6, 10, false, d, Src::I(1));
                } else if ins.op == op::NOT {
                    self.rr(wd(k), 0xf7, 2, d);
                    if small && !sg {
                        self.ext(d, d, k);
                    }
                } else if small {
                    self.rr(if k & 3 == 1 { P16 } else { P8 }, 0xf6 | (k & 3) as u32, 3, d);
                    self.trap_if(O);
                    self.ext(d, d, k);
                } else {
                    self.rr(wd(k), 0xf7, 3, d);
                    self.trap_if(O);
                }
                self.fin(b, i, d);
            }
            op::ADD | op::SUB | op::WADD | op::WSUB | op::AND | op::OR | op::XOR => {
                let (mut x, mut y) = (x, y);
                let o = match ins.op {
                    op::ADD | op::WADD => 0,
                    op::SUB | op::WSUB => 5,
                    op::AND => 4,
                    op::OR => 1,
                    _ => 6,
                };
                if o != 5 && b.cval(x).is_some() {
                    std::mem::swap(&mut x, &mut y);
                }
                let chk = matches!(ins.op, op::ADD | op::SUB);
                let n = self.reg(b, x, A);
                let s = self.src(b, y, k, B);
                let d = self.dst(b, i);
                match s {
                    // Sums that need no flags, in one instruction.
                    Src::R(m) if o == 0 && !chk && d != n && d != m => self.rmx(wd(k), LEA, d, n, m, 0, 0),
                    Src::I(v) if o == 0 && !chk && d != n => self.rm(wd(k), LEA, d, n, v),
                    _ => self.three(o, k, chk, d, n, s),
                }
                if chk {
                    self.trap_if(if sg { O } else { LO });
                }
                if small && matches!(o, 0 | 5) {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            op::ALOAD => {
                let (n, off) = self.base(b, x, A);
                let d = self.dst(b, i);
                self.memx(false, k, d, n, None, off);
                self.fin(b, i, d);
            }
            op::ASTORE | op::AXCHG | op::AADD => {
                let m = self.reg(b, y, A);
                self.mov(A, m);
                let (n, off) = self.base(b, x, B);
                let (f, byte) = Self::locked(k, A);
                // `xchg` always locks.
                if ins.op == op::AADD {
                    self.e(0xf0, 1);
                    self.rm(f, 0xc10f - (byte << 8), A, n, off);
                } else {
                    self.rm(f, 0x87 - byte, A, n, off);
                }
                if ins.op != op::ASTORE {
                    let d = self.dst(b, i);
                    if small {
                        self.ext(d, A, k);
                    } else {
                        self.mov(d, A);
                    }
                    self.fin(b, i, d);
                }
            }
            op::ACAS => {
                let (n, off) = self.base(b, x, B);
                self.addi(B, n, off as i64);
                let mut m = self.reg(b, b.extra[y as usize + 1], A);
                let lost = m == A;
                if lost {
                    self.mov(XB, A);
                }
                let o = self.reg(b, b.extra[y as usize], A);
                self.mov(A, o);
                let save = lost && self.used(RDX);
                if lost {
                    if save {
                        self.push(RDX);
                    }
                    self.mov(RDX, XB);
                    m = RDX;
                }
                let (f, byte) = Self::locked(k, m);
                self.e(0xf0, 1);
                self.rm(f, 0xb10f - (byte << 8), m, B, 0);
                if save {
                    self.pop(RDX);
                }
                let d = self.dst(b, i);
                if small {
                    self.ext(d, A, k);
                } else {
                    self.mov(d, A);
                }
                self.fin(b, i, d);
            }
            op::UN => {
                let n = self.reg(b, x, A);
                let f = wd(k);
                match y {
                    un::BSWAP => {
                        let d = self.dst(b, i);
                        self.mov(d, n);
                        self.e((0x40 | f / W * 8 | d >> 3 | 0x0f << 8 | (0xc8 | d & 7) << 16) as u64, 3);
                        self.fin(b, i, d);
                    }
                    un::CTPOP => {
                        let d = self.dst(b, i);
                        if self.can(isa::POPCNT) {
                            self.rr(F3 | f, 0xb80f, d, n);
                        } else {
                            self.count_bits(k, d, n);
                        }
                        self.fin(b, i, d);
                    }
                    un::CLZ if self.can(isa::LZCNT) => {
                        let d = self.dst(b, i);
                        self.rr(F3 | f, 0xbd0f, d, n);
                        self.fin(b, i, d);
                    }
                    un::CTZ if self.can(isa::BMI1) => {
                        let d = self.dst(b, i);
                        self.rr(F3 | f, 0xbc0f, d, n);
                        self.fin(b, i, d);
                    }
                    // bsr, bsf: of 0 they give nothing.
                    _ => {
                        debug_assert!(matches!(y, un::CLZ | un::CTZ));
                        let w = 8 << (k & 3);
                        self.movi(B, if y == un::CLZ { 2 * w - 1 } else { w });
                        self.rr(f, if y == un::CLZ { 0xbd0f } else { 0xbc0f }, A, n);
                        self.rr(0, 0x440f, A, B);
                        if y == un::CLZ {
                            self.alu(6, 10, false, A, Src::I(w as i32 - 1));
                        }
                        let d = self.dst(b, i);
                        self.mov(d, A);
                        self.fin(b, i, d);
                    }
                }
            }
            op::ROR => {
                let n = self.reg(b, x, A);
                if let Some(v) = b.cval(y) {
                    let d = self.dst(b, i);
                    if self.can(isa::BMI2) {
                        self.vex(F2 | wd(k), 3, 0xf0, d, 0, n);
                    } else {
                        self.mov(d, n);
                        self.rr(wd(k), 0xc1, 1, d);
                    }
                    self.e(v as u64, 1);
                    return self.fin(b, i, d);
                }
                let m = self.reg(b, y, B);
                self.mov(A, n);
                self.by_cl(1, k, m);
                let d = self.dst(b, i);
                self.mov(d, A);
                self.fin(b, i, d);
            }
            op::BITS => {
                let n = self.freg(b, x, XA);
                let d = self.dst(b, i);
                self.xr(P16 | wd(k), 0x7e0f, n & 31, d);
                self.fin(b, i, d);
            }
            op::UMULH => {
                let n = self.reg(b, x, A);
                let mut m = self.reg(b, y, B);
                self.mov(A, n);
                let save = self.used(RDX);
                if m == RDX {
                    self.mov(B, RDX);
                    m = B;
                }
                if save {
                    self.push(RDX);
                }
                self.rr(W, 0xf7, 4, m);
                self.mov(A, RDX);
                if save {
                    self.pop(RDX);
                }
                let d = self.dst(b, i);
                self.mov(d, A);
                self.fin(b, i, d);
            }
            op::MUL | op::WMUL => {
                let chk = ins.op == op::MUL;
                let (mut x, mut y) = (x, y);
                if b.cval(x).is_some() {
                    std::mem::swap(&mut x, &mut y);
                }
                let n = self.reg(b, x, A);
                if chk && k & 7 == 3 {
                    // rdx:rax, and the carry flag says if rdx matters.
                    let m = self.reg(b, y, B);
                    self.mov(A, n);
                    let save = self.used(RDX);
                    if save {
                        self.push(RDX);
                    }
                    self.rr(W, 0xf7, 4, m);
                    if save {
                        self.pop(RDX);
                    }
                    self.trap_if(O);
                    let d = self.dst(b, i);
                    self.mov(d, A);
                    return self.fin(b, i, d);
                }
                // The product of unsigned values of 32 bits or less is exact in the next larger register.
                let w = if chk && k & 7 == 2 { W } else { wd(k) };
                let s = self.src(b, y, if w != wd(k) { KPTR } else { k }, B);
                let d = self.dst(b, i);
                match s {
                    Src::I(v) if !chk && self.times(w, d, n, v as i64) => {}
                    Src::I(v) => {
                        self.rr(w, if fits8(v) { 0x6b } else { 0x69 }, d, n);
                        self.e(v as u32 as u64, if fits8(v) { 1 } else { 4 });
                    }
                    Src::R(m) if m == d => self.rr(w, IMUL, d, n),
                    Src::R(m) => {
                        self.mov(d, n);
                        self.rr(w, IMUL, d, m);
                    }
                    Src::M(off) => {
                        self.mov(d, n);
                        self.rm(w, IMUL, d, RSP, off);
                    }
                }
                if chk {
                    let q = if d == A { B } else { A };
                    if small {
                        if sg {
                            self.ext(q, d, k);
                            self.alu(7, 10, false, q, Src::R(d));
                            self.trap_if(NE);
                        } else {
                            self.alu(7, 10, false, d, Src::I((1 << (8 << (k & 3))) - 1));
                            self.trap_if(HI);
                        }
                    } else if sg {
                        self.trap_if(O);
                    } else {
                        self.mov(q, d);
                        self.rr(W, 0xc1, 5, q);
                        self.e(32, 1);
                        self.trap_if(NE);
                    }
                }
                if small {
                    self.ext(d, d, k);
                }
                self.fin(b, i, d);
            }
            op::DIV | op::REM => self.div(b, i, k, b.lib & crate::pre::OPT != 0 || g.opt.has(crate::opt::DIV)),
            op::SHL | op::SHR => {
                let bits = 8u32 << (k & 3);
                let o = if ins.op == op::SHL {
                    4
                } else if sg {
                    7
                } else {
                    5
                };
                let n = self.reg(b, x, A);
                match b.cval(y).map(|v| if nochk { v & (bits as i64 - 1) } else { v }) {
                    Some(v) if (0..bits as i64).contains(&v) => {
                        let d = self.dst(b, i);
                        self.mov(d, n);
                        if v != 0 {
                            self.rr(wd(k), 0xc1, o, d);
                            self.e(v as u64, 1);
                        }
                        if small && o == 4 {
                            self.ext(d, d, k);
                        }
                        self.fin(b, i, d);
                    }
                    _ => {
                        let m = self.reg(b, y, B);
                        // Negative amounts are huge when viewed unsigned at the register width of canonical small
                        // values. Without the check the shift itself takes the amount modulo 32 or 64.
                        let m = if b.below(y, bits) {
                            m
                        } else if !nochk {
                            self.alu(7, KPTR, false, m, Src::I(bits as i32));
                            self.trap_if(HS);
                            m
                        } else if small {
                            self.mov(B, m);
                            self.alu(4, KPTR, false, B, Src::I(bits as i32 - 1));
                            B
                        } else {
                            m
                        };
                        if self.can(isa::BMI2) {
                            // shlx, shrx, sarx
                            let f = match o {
                                4 => P16,
                                5 => F2,
                                _ => F3,
                            };
                            let d = self.dst(b, i);
                            self.vex(f | wd(k), 2, 0xf7, d, m, n);
                            if small && o == 4 {
                                self.ext(d, d, k);
                            }
                            return self.fin(b, i, d);
                        }
                        self.mov(A, n);
                        self.by_cl(o, k, m);
                        if small && o == 4 {
                            self.ext(A, A, k);
                        }
                        let d = self.dst(b, i);
                        self.mov(d, A);
                        self.fin(b, i, d);
                    }
                }
            }
            _ => unreachable!("op {}", ins.op),
        }
    }
    fn place(&mut self, b: &Ir, at: u32, n: usize, ptr: Ref, sret: Ref) {
        let get = |s: &Self, j: usize| {
            if at == NONE {
                s.fl[j]
            } else {
                (b.extra[at as usize + j], 0, 0)
            }
        };
        // What is needed after the arguments must not be in the way.
        for r in [ptr, sret] {
            if r != NOREF && rk(r) == TMP && b.insts[ri(r)].x & CROSS == 0 {
                let l = self.loc[ri(r)];
                if matches!(l.k, Lk::Reg | Lk::Addr) && Self::ARGS >> l.r & 1 != 0 {
                    self.addi(A, l.r as u32, l.off as i64);
                    let s = self.slot();
                    self.mem(true, KPTR, A, RSP, s);
                    if l.own {
                        self.release(l.r as u32);
                    }
                    self.loc[ri(r)] = Loc { k: Lk::Slot, own: false, r: 0, off: s };
                }
            }
        }
        for j in 6..n {
            let (a, o, k) = get(self, j);
            let r = if k != 0 {
                let (n, off) = self.base(b, a, A);
                self.mem(false, k, A, n, off + o);
                A
            } else {
                self.reg(b, a, A)
            };
            self.mem(true, KPTR, r, RSP, (j as i32 - 6) * 8);
        }
        // Those that come out of registers that other arguments go to: (register, offset, load kind or 0x80 for an
        // address, target).
        let mut mv = [(0u32, 0i32, 0u8, 0u32); 6];
        let (mut q, mut moved) = (0, 0u32);
        for j in 0..n.min(6) {
            let (a, o, k) = get(self, j);
            if rk(a) != TMP || b.insts[ri(a)].x & CROSS != 0 {
                continue;
            }
            let l = self.loc[ri(a)];
            if !matches!(l.k, Lk::Reg | Lk::Addr) || Self::ARGS >> l.r & 1 == 0 {
                continue;
            }
            mv[q] = (
                l.r as u32,
                l.off + o,
                if k != 0 {
                    k
                } else if l.k == Lk::Addr {
                    0x80
                } else {
                    0
                },
                Self::arg(j),
            );
            q += 1;
            moved |= 1 << j;
        }
        while q > 0 {
            // One whose target nobody else reads; if there is none, rax makes room.
            let i = (0..q)
                .find(|&i| (0..q).all(|j| j == i || mv[j].0 != mv[i].3))
                .unwrap_or_else(|| {
                    let r = mv[0].0;
                    self.mov(A, r);
                    for m in &mut mv[..q] {
                        if m.0 == r {
                            m.0 = A;
                        }
                    }
                    (0..q).find(|&i| mv[i].3 == r).unwrap()
                });
            let (r, o, k, d) = mv[i];
            match k {
                0 => self.mov(d, r),
                0x80 => self.addi(d, r, o as i64),
                _ => self.piece(k, d, r, o),
            }
            q -= 1;
            mv[i] = mv[q];
        }
        for j in 0..n.min(6) {
            let (a, o, k) = get(self, j);
            let d = Self::arg(j);
            if moved >> j & 1 != 0 {
                self.done(ri(a));
            } else if k != 0 {
                let (n, off) = self.base(b, a, d);
                self.piece(k, d, n, off + o);
            } else {
                let (n, off) = self.base(b, a, d);
                self.addi(d, n, off as i64);
            }
        }
    }
    fn simd(&mut self, g: &G, b: &Ir, i: usize) -> bool {
        self.simd1(g, b, i)
    }
    fn blob(&mut self, g: &G, b: &Ir, x: usize) -> usize {
        self.blob1(g, b, x)
    }
    fn call_to(&mut self, g: &G, target: CodeRef) {
        let f = if let Some(f) = target.as_fn() {
            Some(&g.fns[f]).filter(|f| f.body == 0)
        } else {
            None
        };
        // The routines for `f16` and `f128`: core only declares them, but every program gets those of
        // compiler_builtins, and calls them as fns of its own.
        let f = f.filter(|f| {
            !(f.cabi
                && crate::inside()
                && g.in_core(f.module)
                && matches!(g.name(g.modules[f.module as usize].name), "soft_" | "cmp_"))
        });
        if f.is_some_and(|f| {
            if f.import & crate::attr::OWN == 0 || g.win.no != 0 {
                f.cabi || !crate::inside()
            } else {
                target.as_fn().is_some_and(|f| f < g.base.fns && g.slotted(f))
            }
        }) {
            self.e(0x15ff, 2);
        } else {
            self.e(0xe8, 1);
        } // an imported fn: through its slot; what the crates of the library declare for each other is none
        self.relocs.push(Reloc { at: self.code.n as u32, target: target.bits() });
        self.e(0, 4);
        // C leaves the upper bits of small results open.
        if let Some(f) = f {
            let k = if f.ret == t::NEVER {
                0
            } else {
                g.layout(g.inner(f.ret)).kind
            };
            if k != 0 && k & 3 < 2 {
                self.ext(A, A, k);
            }
        }
    }
    fn short_routine(&mut self, b: &Ir, i: usize, routine: u32) -> bool {
        // Bit 3: what is not exact is no fault.
        let how = match routine {
            crate::routines::FLOOR => 9,
            crate::routines::CEIL => 10,
            crate::routines::TRUNC => 11,
            crate::routines::RINT => 8,
            _ => return false,
        };
        if !self.can(isa::SSE41) {
            return false;
        }
        let n = self.freg(b, b.extra[b.insts[i].b as usize + 2], XA) & 31;
        // roundsd xmm0, n
        let round = Opcode { prefix: Prefix::P66, map: Map::M3a, op: 0x0b, wide: false };
        if self.vex && self.as_vex(round, Operands::registers(0, n)) {
            self.e(how, 1);
        } else {
            self.e(0x66, 1);
            if n > 7 {
                self.e(0x41, 1);
            }
            self.e(0x0b_3a0f | ((0xc0 | n & 7) as u64) << 24 | how << 32, 5);
        }
        self.mov(A, XA);
        self.free |= Self::ARGS;
        if b.insts[i].uses != 0 {
            self.result(b, i);
        }
        true
    }
    fn call_reg(&mut self, r: u32) {
        self.rr(0, 0xff, 2, r);
    }
    fn result(&mut self, b: &Ir, i: usize) {
        let ins = b.insts[i];
        if ins.x & CROSS != 0 {
            let h = self.home[cross(b, i)];
            if h < 0 {
                self.mem(true, KPTR, A, RSP, !h);
            } else if h != i32::MAX {
                self.mov(h as u32, A);
            }
        } else if ins.uses != 0 {
            // If rdx is still to be read, then no argument register.
            let d = if i + 1 < b.insts.len() && b.insts[i + 1].op == op::RET2 {
                let d = self.alloc(i as u32);
                self.loc[i] = Loc { k: Lk::Reg, own: true, r: d as u8, off: 0 };
                d
            } else {
                self.dst(b, i)
            };
            self.mov(d, A);
        }
    }
    fn tail(&mut self, target: CodeRef) {
        self.e(0xe9, 1);
        self.relocs.push(Reloc { at: self.code.n as u32, target: target.bits() });
        self.e(0, 4);
    }
    fn unless_flag(&mut self, off: i32) -> usize {
        self.rm(0, 0x80, 7, RSP, off);
        self.e(0, 1);
        self.jcc(EQ);
        self.code.n - 4
    }
    fn among(&mut self, k: u8, r: u32, v: i64, n: u32) -> u32 {
        if n == 1 {
            if v == 0 {
                self.rr(wd(k), 0x85, r, r);
            } else if v as i32 as i64 == v || k & 3 < 3 {
                self.alu(7, k, false, r, Src::I(v as i32));
            } else {
                self.movi(B, v);
                self.alu(7, k, false, r, Src::R(B));
            }
            return EQ;
        }
        self.mov(A, r);
        if v as i32 as i64 == v || k & 3 < 3 {
            self.alu(5, k, false, A, Src::I(v as i32));
        } else {
            self.movi(B, v);
            self.alu(5, k, false, A, Src::R(B));
        }
        self.small(A, k & !4);
        self.alu(7, k, false, A, Src::I(n as i32));
        LO
    }
    fn skip_always(&mut self) -> usize {
        self.e(0xe9, 5);
        self.code.n - 4
    }
    fn skip_if(&mut self, cc: u32) -> usize {
        self.jcc(cc);
        self.code.n - 4
    }
    fn jump_if(&mut self, b: &Ir, l: u32, cc: u32) {
        self.to_label(b, l, cc);
    }
    fn set_if(&mut self, d: u32, cc: u32) {
        self.rr(0, 0x900f | cc << 8, 0, A);
        self.rr(0, MOVZX, d, A);
    }
    fn sext(&mut self, r: u32) {
        self.rr(W, 0x63, r, r);
    }
    fn count_down(&mut self, r: u32, top: u32) {
        self.alu(5, KPTR, false, r, Src::I(1));
        self.jcc(NE);
        let at = self.code.n - 4;
        self.patch(at, top);
    }
    fn glue_enter(&mut self, n: u32) {
        for r in &Self::KEEP[..n as usize] {
            self.push(*r);
        }
        if n == 2 {
            self.push(RAX);
        }
    }
    fn glue_leave(&mut self, n: u32) {
        if n == 2 {
            self.pop(RCX);
        }
        for r in Self::KEEP[..n as usize].iter().rev() {
            self.pop(*r);
        }
    }
    fn ret(&mut self) {
        self.e(0xc3, 1);
    }
    fn shr(&mut self, r: u32, n: u32) {
        self.rr(W, 0xc1, 5, r);
        self.e(n as u64, 1);
    }
    fn join(&mut self, d: u32, s: u32, n: u32) {
        self.rr(W, 0xc1, 4, s);
        self.e(n as u64, 1);
        self.rr(W, 0x09, s, d);
    }
    fn small(&mut self, r: u32, k: u8) {
        if k & 3 < 2 {
            self.ext(r, r, k);
        }
    }
    fn fill(&mut self, g: &G, b: &Ir, i: usize) {
        let ins = b.insts[i];
        let e = ins.a as usize;
        let l = g.layout(res(g, b.ltres, ins.ty));
        let (dp, doff, val, cnt) =
            (b.extra[e], b.extra[e + 1] as i32, b.extra[e + 2], g.flen(b.ltres, Len::of_bits(b.extra[e + 3]), l.size));
        if l.size == 0 || cnt == 0 {
            self.drop1(b, dp);
            self.drop1(b, val);
            return;
        }
        // One of the size of a number that is in memory is loaded.
        let mem = ins.x != 0 && matches!(l.size, 1 | 2 | 4 | 8);
        let kind = if mem { 8 | l.size.trailing_zeros() as u8 } else { l.kind };
        if mem || l.kind != 0 && ins.x == 0 {
            let bytes = (cnt as u64 * l.size as u64) as u32;
            if !mem && b.cval(val) == Some(0) {
                self.xr(P16, 0xef0f, 0, 0);
            } else {
                let v = if mem {
                    let (s, so) = self.base(b, val, A);
                    self.mem(false, kind, A, s, so);
                    A
                } else {
                    self.ireg(b, val, A)
                };
                self.xr(P16 | wd(kind), 0x6e0f, 0, v); // movd, movq
                if kind & 3 == 0 {
                    self.xr(P16, 0x600f, 0, 0);
                } // punpcklbw
                if kind & 3 < 2 {
                    self.e(0x00c0_700f_f2, 5);
                } // pshuflw 0
                self.xr(P16, 0x700f, 0, 0);
                self.e(if kind & 3 == 3 { 0x44 } else { 0 }, 1); // pshufd
            }
            let (n, off) = self.base(b, dp, B);
            let off = off + doff;
            if bytes < 16 {
                let mut o = 0;
                if bytes & 8 != 0 {
                    self.xm(P16, 0xd60f, 0, n, off);
                    o += 8;
                }
                if bytes & 4 != 0 {
                    self.xm(P16, 0x7e0f, 0, n, off + o);
                    o += 4;
                }
                if bytes & 3 != 0 {
                    self.xr(P16, 0x7e0f, 0, A);
                }
                if bytes & 2 != 0 {
                    self.mem(true, 9, A, n, off + o);
                    o += 2;
                }
                if bytes & 1 != 0 {
                    self.mem(true, 8, A, n, off + o);
                }
                return;
            }
            if bytes > 128 {
                self.blocks(n, off, None, bytes);
            } else {
                for j in 0..bytes as i32 / 16 {
                    self.xm(0, MOVUPS + 0x100, 0, n, off + j * 16);
                }
            }
            if bytes & 15 != 0 {
                self.xm(0, MOVUPS + 0x100, 0, n, off + bytes as i32 - 16);
            }
            return;
        }
        let (s, so) = self.base(b, val, A);
        let (n, off) = self.base(b, dp, B);
        let off = off + doff;
        self.copy(n, off, s, so, l.size);
        if cnt > 1 {
            // A forward copy that overlaps itself repeats the first element.
            self.addi(A, n, off as i64);
            for r in [RDI, RSI, RCX] {
                self.push(r);
            }
            self.mov(RSI, A);
            self.addi(RDI, A, l.size as i64);
            let n = (cnt as i64 - 1) * l.size as i64;
            if l.size & 7 == 0 {
                self.movi(RCX, n / 8);
                self.e(0xa5_48f3, 3);
            } else {
                self.movi(RCX, n);
                self.e(0xa4f3, 2);
            } // rep movsq, movsb: one element after the other, as they overlap
            for r in [RCX, RSI, RDI] {
                self.pop(r);
            }
        }
    }
}

/// Each instruction that `vexed` knows, in the old form and in the new one, has to be the same to a disassembler, with
/// the operand that is new where it belongs. Only where `objdump` for x86-64 is.
#[test]
fn vex_forms() {
    let mut cases = vec![];
    let (mut old, mut new) = (vec![], vec![]);
    let slot = |to: &mut Vec<u8>, bytes: &[u8], number: bool| {
        let n = to.len() + 16;
        to.extend(bytes);
        to.extend(number.then_some(1));
        to.resize(n, 0x90);
    };
    // The result in register 1 or 9, the other operand in 2 or 10, or in memory at rdx or r10.
    let maps = [(Map::Plain, &[][..]), (Map::M38, &[0x38]), (Map::M3a, &[0x3a])];
    let prefixes = [(Prefix::No, &[][..]), (Prefix::P66, &[0x66]), (Prefix::F3, &[0xf3]), (Prefix::F2, &[0xf2])];
    let mut all = vec![];
    for (prefix, first) in prefixes {
        for (map, escape) in maps {
            for op in 0..=255 {
                for wide in [false, true] {
                    all.push((Opcode { prefix, map, op, wide }, first, escape));
                }
            }
        }
    }
    let places = [
        Operands::registers(1, 2),
        Operands::registers(9, 10),
        Operands { mode: 2, reg: 1, index: 0, base: 2 },
        Operands { mode: 2, reg: 9, index: 0, base: 10 },
    ];
    for ((o, first, escape), at) in all.into_iter().flat_map(|a| places.map(|p| (a, p))) {
        // Where the number of 64 bits counts: with a general register.
        let general = matches!((o.map, o.op), (Map::Plain, 0x2a | 0x2c | 0x2d | 0x6e | 0x7e) | (Map::M3a, 0x16 | 0x22));
        if o.wide && (!general || o.prefix == Prefix::F3 && o.op == 0x7e) {
            continue;
        }
        let Some(start) = vex_start(o, at) else { continue };
        let number = o.map == Map::M3a || o.map == Map::Plain && matches!(o.op, 0x70..=0x73 | 0xc2 | 0xc4..=0xc6);
        let rex = 0x40 | ((o.wide as u32) << 3 | (at.reg >> 3) << 2 | at.base >> 3) as u8;
        let mut l = first.to_vec();
        l.extend((rex != 0x40).then_some(rex));
        l.push(0x0f);
        l.extend(escape);
        l.extend([o.op, at.mode | ((at.reg & 7) << 3) as u8]);
        slot(&mut old, &l, number);
        slot(&mut new, &start.bytes.to_le_bytes()[..start.len], number);
        cases.push((o, at.has_memory()));
    }
    let shown = |bytes: &[u8], name: &str| -> Option<Vec<String>> {
        let file = std::env::temp_dir().join(format!("vex-forms-{}-{name}", std::process::id()));
        std::fs::write(&file, bytes).unwrap();
        let done = std::process::Command::new("objdump")
            .args(["-D", "-b", "binary", "-m", "i386:x86-64", "-M", "intel", "--no-show-raw-insn"])
            .arg(&file)
            .output();
        std::fs::remove_file(&file).unwrap();
        let text = String::from_utf8(done.ok().filter(|d| d.status.success())?.stdout).unwrap();
        let at = |l: &str| {
            Some((
                usize::from_str_radix(l.split(':').next()?.trim(), 16).ok()?,
                l.split_once(":\t")?.1.split_whitespace().collect::<Vec<_>>().join(" "),
            ))
        };
        Some(text.lines().filter_map(at).filter(|l| l.0 % 16 == 0).map(|l| l.1).collect())
    };
    let (Some(old), Some(new)) = (shown(&old, "old"), shown(&new, "new")) else {
        return;
    };
    assert!(cases.len() > 700 && old.len() == cases.len() && new.len() == cases.len());
    let mut bad = 0;
    for ((case, old), new) in cases.iter().zip(&old).zip(&new) {
        let (name, operands) = old.split_once(' ').unwrap_or((old, ""));
        // Some have no form with a register there, or none with memory.
        if old.contains("(bad)") && new.contains("(bad)") {
            continue;
        }
        let first = operands.split(',').next().unwrap();
        let want = match vexed(case.0, case.1).unwrap() {
            Vexed::Two => format!("v{name} {operands}"),
            _ => format!("v{name} {first},{operands}"),
        };
        if *new != want {
            eprintln!("{case:x?}: `{old}` became `{new}`");
            bad += 1;
        }
    }
    assert_eq!(bad, 0);
}
