//! arm64 instruction encoding.

pub type Reg = u32;
pub const SP: Reg = 31;
pub const ZR: Reg = 31;
pub const FP: Reg = 29;

/// Condition codes.
#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Cond {
    Eq = 0, Ne = 1, Hs = 2, Lo = 3, Vs = 6, Hi = 8, Ls = 9, Ge = 10, Lt = 11, Gt = 12, Le = 13,
}
impl Cond {
    pub fn invert(self) -> u32 {
        self as u32 ^ 1
    }
}

// Three-register forms, 64-bit.
pub const ADD: u32 = 0x8B00_0000;
pub const ADDS: u32 = 0xAB00_0000;
pub const SUB: u32 = 0xCB00_0000;
pub const SUBS: u32 = 0xEB00_0000;
pub const AND: u32 = 0x8A00_0000;
pub const ORR: u32 = 0xAA00_0000;
pub const EOR: u32 = 0xCA00_0000;
pub const ORN: u32 = 0xAA20_0000;
pub const MUL: u32 = 0x9B00_7C00;
pub const UMULH: u32 = 0x9BC0_7C00;
pub const SMULH: u32 = 0x9B40_7C00;
pub const UDIV: u32 = 0x9AC0_0800;
pub const SDIV: u32 = 0x9AC0_0C00;
pub const LSLV: u32 = 0x9AC0_2000;
pub const LSRV: u32 = 0x9AC0_2400;
pub const ASRV: u32 = 0x9AC0_2800;

pub fn rrr(op: u32, rd: Reg, rn: Reg, rm: Reg) -> u32 {
    op | rm << 16 | rn << 5 | rd
}
/// `subs rd, rn, rm, asr #n`
pub fn subs_asr(rd: Reg, rn: Reg, rm: Reg, n: u32) -> u32 {
    0xEB80_0000 | rm << 16 | n << 10 | rn << 5 | rd
}
/// `subs xzr, rn, rm, <extend>`: compares with the low `size` bytes of `rm`, extended.
pub fn cmp_ext(rn: Reg, rm: Reg, size: u8, signed: bool) -> u32 {
    let option = size.trailing_zeros() | (signed as u32) << 2;
    0xEB20_0000 | rm << 16 | option << 13 | rn << 5 | ZR
}
/// `rd = rn * rm + ra`
pub fn madd(rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> u32 {
    0x9B00_0000 | rm << 16 | ra << 10 | rn << 5 | rd
}
/// `rd = ra - rn * rm`
pub fn msub(rd: Reg, rn: Reg, rm: Reg, ra: Reg) -> u32 {
    0x9B00_8000 | rm << 16 | ra << 10 | rn << 5 | rd
}
/// `op` is the plain immediate form of ADD, ADDS, SUB or SUBS; `imm < 4096`, optionally shifted by 12.
pub fn rri(op: u32, rd: Reg, rn: Reg, imm: u32, shift12: bool) -> u32 {
    op | (shift12 as u32) << 22 | imm << 10 | rn << 5 | rd
}
pub const ADD_IMM: u32 = 0x9100_0000;
pub const ADDS_IMM: u32 = 0xB100_0000;
pub const SUB_IMM: u32 = 0xD100_0000;
pub const SUBS_IMM: u32 = 0xF100_0000;

pub fn mov(rd: Reg, rm: Reg) -> u32 {
    rrr(ORR, rd, ZR, rm)
}
pub fn movz(rd: Reg, imm: u32, shift: u32) -> u32 {
    0xD280_0000 | shift << 21 | imm << 5 | rd
}
pub fn movn(rd: Reg, imm: u32, shift: u32) -> u32 {
    0x9280_0000 | shift << 21 | imm << 5 | rd
}
pub fn movk(rd: Reg, imm: u32, shift: u32) -> u32 {
    0xF280_0000 | shift << 21 | imm << 5 | rd
}
pub fn cset(rd: Reg, c: Cond) -> u32 {
    0x9A9F_07E0 | c.invert() << 12 | rd
}

/// The size and opc bits of a load that extends to 64 bits, or of a store.
fn ls_bits(size: u8, signed_load: bool, load: bool) -> u32 {
    let opc = match (load, signed_load && size < 8) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 2,
    };
    size.trailing_zeros() << 30 | opc << 22
}
/// Unsigned scaled immediate offset.
pub fn ls_imm(load: bool, size: u8, signed: bool, rt: Reg, rn: Reg, off: u32) -> u32 {
    0x3900_0000 | ls_bits(size, signed, load) | (off / size as u32) << 10 | rn << 5 | rt
}
/// Unscaled signed 9-bit offset.
pub fn ls_unscaled(load: bool, size: u8, signed: bool, rt: Reg, rn: Reg, off: u32) -> u32 {
    0x3800_0000 | ls_bits(size, signed, load) | off << 12 | rn << 5 | rt
}
/// `ldp`/`stp` of 128-bit registers, post-incrementing `rn` by `inc`, a multiple of 16.
pub fn q_pair(load: bool, rt: Reg, rt2: Reg, rn: Reg, inc: u32) -> u32 {
    0xAC80_0000 | (load as u32) << 22 | inc / 16 << 15 | rt2 << 10 | rn << 5 | rt
}
/// `ldr`/`str` of a 128-bit register, scaled offset.
pub fn q_imm(load: bool, rt: Reg, rn: Reg, off: u32) -> u32 {
    0x3D80_0000 | (load as u32) << 22 | (off / 16) << 10 | rn << 5 | rt
}
/// `stp x29, x30, [sp, #-16]!`
pub const PUSH_FP_LR: u32 = 0xA9BF_7BFD;
/// `ldp x29, x30, [sp], #16`
pub const POP_FP_LR: u32 = 0xA8C1_7BFD;

pub const RET: u32 = 0xD65F_03C0;
pub const BRK: u32 = 0xD420_0020;
pub const B: u32 = 0x1400_0000;
pub const BL: u32 = 0x9400_0000;
pub fn b_cond(cond: u32) -> u32 {
    0x5400_0000 | cond
}
pub fn br(rn: Reg) -> u32 {
    0xD61F_0000 | rn << 5
}
pub fn blr(rn: Reg) -> u32 {
    0xD63F_0000 | rn << 5
}
/// Fills in the 26-bit word offset of `b`/`bl`.
pub fn with_imm26(insn: u32, words: i64) -> u32 {
    insn | (words as u32 & 0x03FF_FFFF)
}
/// Fills in the 19-bit word offset of `b.cond`.
pub fn with_imm19(insn: u32, words: i64) -> u32 {
    insn | (words as u32 & 0x7FFFF) << 5
}
pub fn adrp(rd: Reg, pages: i64) -> u32 {
    let p = pages as u32;
    0x9000_0000 | (p & 3) << 29 | (p >> 2 & 0x7FFFF) << 5 | rd
}
