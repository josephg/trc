//! IR -> arm64 machine code. No register allocation: operands are loaded, and results stored, per instruction.
//!
//! Internal calling convention: scalars and aggregates of up to 16 bytes travel in x0-x7 (one register per
//! 8 bytes), larger aggregates by pointer (the callee copies them); what does not fit goes to 8-byte stack
//! slots. Results of up to 16 bytes return in x0 and x1, larger ones through the pointer in x8. For scalars
//! this coincides with the C convention, except for the packing of narrow stack arguments.
use crate::arm64::*;
use crate::ir::*;
use crate::types::Scalar;

/// A page-relative reference: `adrp` + `add` (or `ldr`) at `site`.
pub struct Fixup {
    pub site: u32,
    pub target: FixTarget,
}
#[derive(Clone, Copy)]
pub enum FixTarget {
    Rodata(u32),
    Data(u32),
    /// The import pointer with this index; the second instruction is an `ldr`.
    Got(u32),
    /// Word index in the code.
    Code(u32),
}

pub struct CodeGen {
    pub code: Vec<u32>,
    pub fixups: Vec<Fixup>,
    /// Word index of each fn, once emitted.
    fns: Vec<u32>,
    /// `bl` instructions to fns that were not emitted yet.
    calls: Vec<(u32, u32)>,
    /// Position where `calls` was last flushed through veneers.
    last_island: u32,
    /// `x16 = adrp/add; br x16` sequences whose target is a fn.
    veneers: Vec<(u32, u32)>,
    panic_fn: u32,

    // State of the current fn.
    labels: Vec<u32>,
    branches: Vec<(u32, Label)>,
    panics: Vec<(u32, Site)>,
    /// Bytes at the bottom of the frame for outgoing arguments.
    out_args: u32,
    /// Conditional branches may be out of range: use an inverted branch around a `b`.
    long: bool,
    overflowed: bool,
}

const UNSET: u32 = u32::MAX;
/// Words between veneer islands, and the safe reach of `bl` (128 MiB is 2^25 words).
const ISLAND_INTERVAL: u32 = 1 << 24;
const MAX_CALL: i64 = 1 << 25;

// Scratch registers. x0-x8 carry arguments.
const X9: Reg = 9;
const X10: Reg = 10;
const X11: Reg = 11;
const ADDR_A: Reg = 12;
const ADDR_D: Reg = 14;
const COUNT: Reg = 15;
const X16: Reg = 16;
const X17: Reg = 17;

fn cond(cc: Cc, signed: bool) -> Cond {
    match (cc, signed) {
        (Cc::Eq, _) => Cond::Eq,
        (Cc::Ne, _) => Cond::Ne,
        (Cc::Lt, true) => Cond::Lt,
        (Cc::Le, true) => Cond::Le,
        (Cc::Gt, true) => Cond::Gt,
        (Cc::Ge, true) => Cond::Ge,
        (Cc::Lt, false) => Cond::Lo,
        (Cc::Le, false) => Cond::Ls,
        (Cc::Gt, false) => Cond::Hi,
        (Cc::Ge, false) => Cond::Hs,
    }
}
fn arg_words(size: u32) -> u32 {
    if size > 16 { 1 } else { size.div_ceil(8) }
}

impl CodeGen {
    /// `header` words are reserved at the start for the file header.
    pub fn new(fn_count: usize, header: usize) -> CodeGen {
        CodeGen {
            code: vec![0; header], fixups: Vec::new(), fns: vec![UNSET; fn_count], calls: Vec::new(),
            last_island: 0, veneers: Vec::new(), panic_fn: 0, labels: Vec::new(),
            branches: Vec::new(), panics: Vec::new(), out_args: 0, long: false, overflowed: false,
        }
    }
    /// The C entry point and the panic routine. Returns the word index of the entry.
    pub fn runtime(&mut self, main: u32, exit: u32) -> u32 {
        // Panic: x0 holds the packed site, kept in x1 for debuggers.
        self.panic_fn = self.here();
        self.emit(mov(1, 0));
        self.imm(0, 101);
        self.call_extern(exit);
        self.emit(BRK);
        let entry = self.here();
        self.emit(PUSH_FP_LR);
        self.emit(rri(ADD_IMM, FP, SP, 0, false));
        self.call_fn(main);
        self.emit(movz(0, 0, 0));
        self.emit(POP_FP_LR);
        self.emit(RET);
        entry
    }
    fn here(&self) -> u32 {
        self.code.len() as u32
    }
    fn emit(&mut self, w: u32) {
        self.code.push(w);
    }

    // ---- operands ----
    fn imm(&mut self, rd: Reg, v: i64) {
        let chunk = |v: i64, i: u32| (v >> (i * 16)) as u32 & 0xFFFF;
        // Start from all ones or all zeros, whichever leaves fewer chunks to set.
        let ones = (0..4).filter(|&i| chunk(v, i) == 0xFFFF).count();
        let zeros = (0..4).filter(|&i| chunk(v, i) == 0).count();
        let skip = if ones > zeros { 0xFFFF } else { 0 };
        let mut first = true;
        for i in 0..4 {
            let c = chunk(v, i);
            if c == skip {
                continue;
            }
            self.emit(match (first, skip) {
                (true, 0) => movz(rd, c, i),
                (true, _) => movn(rd, c ^ 0xFFFF, i),
                _ => movk(rd, c, i),
            });
            first = false;
        }
        if first {
            self.emit(if skip == 0 { movz(rd, 0, 0) } else { movn(rd, 0, 0) });
        }
    }
    fn add_imm(&mut self, rd: Reg, rn: Reg, n: u32) {
        if n < 1 << 24 {
            let (hi, lo) = (n >> 12, n & 0xFFF);
            if hi != 0 {
                self.emit(rri(ADD_IMM, rd, rn, hi, true));
            }
            if hi == 0 || lo != 0 {
                self.emit(rri(ADD_IMM, rd, if hi != 0 { rd } else { rn }, lo, false));
            }
        } else {
            self.imm(X17, n as i64);
            // The extended-register form (uxtx) accepts sp.
            self.emit(0x8B20_6000 | X17 << 16 | rn << 5 | rd);
        }
    }
    /// Reduces an address to register + offset, using `scratch` if needed.
    fn addr(&mut self, m: Mem, scratch: Reg) -> (Reg, u32) {
        match m.base {
            Base::Frame => (SP, m.off + self.out_args),
            Base::Ptr(slot) => {
                self.access(true, 8, false, scratch, SP, slot + self.out_args);
                (scratch, m.off)
            }
            Base::Rodata | Base::Data => {
                let target = if m.base == Base::Data { FixTarget::Data(m.off) } else { FixTarget::Rodata(m.off) };
                self.fixups.push(Fixup { site: self.here(), target });
                self.emit(adrp(scratch, 0));
                self.emit(rri(ADD_IMM, scratch, scratch, 0, false));
                (scratch, 0)
            }
        }
    }
    fn access(&mut self, load: bool, size: u8, signed: bool, rt: Reg, rn: Reg, off: u32) {
        if off % size as u32 == 0 && off / (size as u32) < 4096 {
            self.emit(ls_imm(load, size, signed, rt, rn, off));
        } else if off < 256 {
            self.emit(ls_unscaled(load, size, signed, rt, rn, off));
        } else {
            self.add_imm(X16, rn, off);
            self.emit(ls_imm(load, size, signed, rt, X16, 0));
        }
    }
    fn load(&mut self, rt: Reg, m: Mem, s: Scalar) {
        let (rn, off) = self.addr(m, ADDR_A);
        self.access(true, s.size, s.signed, rt, rn, off);
    }
    fn store(&mut self, rt: Reg, m: Mem, size: u8) {
        let (rn, off) = self.addr(m, ADDR_D);
        self.access(false, size, false, rt, rn, off);
    }
    /// Loads an operand, extended to 64 bits.
    fn opd(&mut self, rt: Reg, o: Opd, s: Scalar) {
        match o {
            Opd::Imm(v) => self.imm(rt, v),
            Opd::Mem(m) => self.load(rt, m, s),
        }
    }
    fn lea(&mut self, rd: Reg, m: Mem) {
        let (rn, off) = self.addr(m, rd);
        if rn != rd || off != 0 {
            self.add_imm(rd, rn, off);
        }
    }
    fn compare(&mut self, a: Opd, b: Opd, s: Scalar) {
        self.opd(X9, a, s);
        match b {
            Opd::Imm(v) if (0..4096).contains(&v) => self.emit(rri(SUBS_IMM, ZR, X9, v as u32, false)),
            _ => {
                self.opd(X10, b, s);
                self.emit(rrr(SUBS, ZR, X9, X10));
            }
        }
    }

    // ---- branches ----
    fn branch_to(&mut self, c: Cond, target: Label) {
        if self.long {
            self.emit(with_imm19(b_cond(c.invert()), 2));
            self.branches.push((self.here(), target));
            self.emit(B);
        } else {
            self.branches.push((self.here(), target));
            self.emit(b_cond(c as u32));
        }
    }
    fn panic_if(&mut self, c: Cond, site: Site) {
        if self.long {
            self.emit(with_imm19(b_cond(c.invert()), 2));
            self.panics.push((self.here(), site));
            self.emit(B);
        } else {
            self.panics.push((self.here(), site));
            self.emit(b_cond(c as u32));
        }
    }
    /// Points the branch at `site` to `target`, both word indices.
    fn patch(&mut self, site: u32, target: u32) {
        let d = target as i64 - site as i64;
        let insn = &mut self.code[site as usize];
        if *insn & 0xFF00_0000 == 0x5400_0000 {
            self.overflowed |= !(-(1 << 18)..1 << 18).contains(&d);
            *insn = with_imm19(*insn, d);
        } else {
            *insn = with_imm26(*insn, d);
        }
    }

    // ---- calls between fns ----
    fn call_known(&mut self, target: u32) {
        let d = target as i64 - self.here() as i64;
        if -d < MAX_CALL {
            self.emit(with_imm26(BL, d));
        } else {
            self.fixups.push(Fixup { site: self.here(), target: FixTarget::Code(target) });
            self.emit(adrp(X16, 0));
            self.emit(rri(ADD_IMM, X16, X16, 0, false));
            self.emit(blr(X16));
        }
    }
    fn call_fn(&mut self, id: u32) {
        let target = self.fns[id as usize];
        if target != UNSET {
            return self.call_known(target);
        }
        self.calls.push((self.here(), id));
        self.emit(BL);
    }
    /// Imports are reached through their pointer in the got.
    fn call_extern(&mut self, import: u32) {
        self.fixups.push(Fixup { site: self.here(), target: FixTarget::Got(import) });
        self.emit(adrp(X16, 0));
        self.emit(0xF940_0000 | X16 << 5 | X16); // ldr x16, [x16, got@pageoff]
        self.emit(blr(X16));
    }
    /// Redirects pending forward calls to veneers before they get out of the reach of `bl`.
    fn island(&mut self) {
        let mut calls = std::mem::take(&mut self.calls);
        calls.sort_unstable_by_key(|c| c.1);
        let mut current = None;
        for (site, id) in calls {
            let mut target = self.fns[id as usize];
            if target == UNSET {
                if current != Some(id) {
                    current = Some(id);
                    self.veneers.push((self.here(), id));
                    self.emit(adrp(X16, 0));
                    self.emit(rri(ADD_IMM, X16, X16, 0, false));
                    self.emit(br(X16));
                }
                target = self.here() - 3;
            }
            self.patch(site, target);
        }
        self.last_island = self.here();
    }
    /// Resolves the remaining calls, after the last fn.
    pub fn finish(&mut self) {
        for (site, id) in std::mem::take(&mut self.calls) {
            self.patch(site, self.fns[id as usize]);
        }
        for (site, id) in std::mem::take(&mut self.veneers) {
            self.fixups.push(Fixup { site, target: FixTarget::Code(self.fns[id as usize]) });
        }
    }

    // ---- fns ----
    pub fn function(&mut self, id: u32, f: &IrFn) {
        if self.here() - self.last_island > ISLAND_INTERVAL {
            self.island();
        }
        let start = self.here();
        let marks = (self.fixups.len(), self.calls.len());
        self.fns[id as usize] = start;
        self.long = false;
        self.overflowed = false;
        self.body(f);
        if self.overflowed {
            self.code.truncate(start as usize);
            self.fixups.truncate(marks.0);
            self.calls.truncate(marks.1);
            self.long = true;
            self.body(f);
        }
    }
    fn body(&mut self, f: &IrFn) {
        self.labels.clear();
        self.labels.resize(f.labels as usize, UNSET);
        self.branches.clear();
        self.panics.clear();
        self.out_args = 0;
        for i in &f.insts {
            if let Inst::Call { callee, args, .. } = i {
                self.out_args = self.out_args.max(stack_args(*callee, &f.args[args.0 as usize..args.1 as usize]));
            }
        }
        self.out_args = self.out_args.next_multiple_of(16);
        let frame = (self.out_args + f.frame_size).next_multiple_of(16);

        self.emit(PUSH_FP_LR);
        self.emit(rri(ADD_IMM, FP, SP, 0, false));
        self.adjust_sp(SUB_IMM, SUB, frame);
        self.params(f, frame);
        for i in &f.insts {
            self.inst(i, f, frame);
        }

        for (site, info) in std::mem::take(&mut self.panics) {
            self.patch(site, self.here());
            self.imm(0, info.0 as i64);
            self.call_known(self.panic_fn);
        }
        for (site, label) in std::mem::take(&mut self.branches) {
            self.patch(site, self.labels[label as usize]);
        }
    }
    fn adjust_sp(&mut self, op_imm: u32, op: u32, n: u32) {
        if n >= 1 << 24 {
            self.imm(X17, n as i64);
            self.emit(op | 0x0020_6000 | X17 << 16 | SP << 5 | SP);
            return;
        }
        if n >> 12 != 0 {
            self.emit(rri(op_imm, SP, SP, n >> 12, true));
        }
        if n & 0xFFF != 0 {
            self.emit(rri(op_imm, SP, SP, n & 0xFFF, false));
        }
    }
    /// Stores the parameters to their slots.
    fn params(&mut self, f: &IrFn, frame: u32) {
        let ptr = Scalar::PTR;
        if f.ret.1 > 16 {
            self.store(8, Mem::frame(f.ret.0), 8);
        }
        let (mut reg, mut stack) = (0, frame + 16);
        let mut large = Vec::new();
        for &(off, size) in &f.params {
            for w in 0..arg_words(size) {
                let src = if reg < 8 {
                    reg += 1;
                    reg - 1
                } else {
                    self.access(true, 8, false, X9, SP, stack);
                    stack += 8;
                    X9
                };
                // The slot of a large aggregate holds its address until all registers are saved.
                self.store(src, Mem::frame(off + w * 8), 8);
            }
            if size > 16 {
                large.push((off, size));
            }
        }
        for (off, size) in large {
            self.load(ADDR_A, Mem::frame(off), ptr);
            self.copy_regs((SP, off + self.out_args), (ADDR_A, 0), size);
        }
    }

    /// Copies `size` bytes between register + offset addresses.
    fn copy_regs(&mut self, (mut rd, mut doff): (Reg, u32), (mut rs, mut soff): (Reg, u32), size: u32) {
        let mut left = size;
        if size > 128 {
            self.add_imm(X10, rs, soff);
            self.add_imm(X11, rd, doff);
            self.imm(COUNT, (size / 32) as i64);
            self.emit(q_pair(true, 0, 1, X10, 32));
            self.emit(q_pair(false, 0, 1, X11, 32));
            self.emit(rri(SUBS_IMM, COUNT, COUNT, 1, false));
            self.emit(with_imm19(b_cond(Cond::Ne as u32), -3));
            (rs, soff, rd, doff, left) = (X10, 0, X11, 0, size % 32);
        } else {
            // Bring both offsets into the range of every access below.
            if soff > 3000 || soff % 16 != 0 {
                self.add_imm(X10, rs, soff);
                (rs, soff) = (X10, 0);
            }
            if doff > 3000 || doff % 16 != 0 {
                self.add_imm(X11, rd, doff);
                (rd, doff) = (X11, 0);
            }
        }
        while left >= 16 {
            self.emit(q_imm(true, 0, rs, soff));
            self.emit(q_imm(false, 0, rd, doff));
            (soff, doff, left) = (soff + 16, doff + 16, left - 16);
        }
        for n in [8u8, 4, 2, 1] {
            if left >= n as u32 {
                self.emit(ls_imm(true, n, false, X9, rs, soff));
                self.emit(ls_imm(false, n, false, X9, rd, doff));
                (soff, doff, left) = (soff + n as u32, doff + n as u32, left - n as u32);
            }
        }
    }

    fn call(&mut self, callee: Callee, args: &[Arg], dst: Mem, size: u32) {
        // Stack arguments first, while no argument register is live.
        let c_abi = matches!(callee, Callee::Extern(_));
        let (mut reg, mut stack) = (0, 0u32);
        let mut in_regs: [(Opd, Scalar); 8] = [(Opd::Imm(0), Scalar::PTR); 8];
        let mut by_ref = 0u8;
        for a in args {
            let (words, large) = match *a {
                Arg::Scalar(o, s) => ([(o, s), (o, s)], None),
                Arg::Agg(m, size) => {
                    ([(Opd::Mem(m), Scalar::PTR), (Opd::Mem(m.add(8)), Scalar::PTR)], (size > 16).then_some(m))
                }
            };
            let count = match *a {
                Arg::Scalar(..) => 1,
                Arg::Agg(_, size) => arg_words(size),
            };
            for &(o, s) in &words[..count as usize] {
                if reg < 8 {
                    in_regs[reg] = (o, s);
                    by_ref |= (large.is_some() as u8) << reg;
                    reg += 1;
                    continue;
                }
                match large {
                    Some(m) => self.lea(X9, m),
                    None => self.opd(X9, o, s),
                }
                let width = if c_abi { s.size } else { 8 };
                stack = stack.next_multiple_of(width as u32);
                self.access(false, width, false, X9, SP, stack);
                stack += width as u32;
            }
        }
        for (r, &(o, s)) in in_regs[..reg].iter().enumerate() {
            match o {
                Opd::Mem(m) if by_ref >> r & 1 != 0 => self.lea(r as Reg, m),
                _ => self.opd(r as Reg, o, s),
            }
        }
        if size > 16 {
            self.lea(8, dst);
        }
        match callee {
            Callee::Fn(id) => self.call_fn(id),
            Callee::Extern(i) => self.call_extern(i),
        }
        match size {
            0 => {}
            1..=16 => {
                self.store(0, dst, if size < 8 { size.next_power_of_two() as u8 } else { 8 });
                if size > 8 {
                    self.store(1, dst.add(8), 8);
                }
            }
            _ => {}
        }
    }
    fn inst(&mut self, i: &Inst, f: &IrFn, frame: u32) {
        match *i {
            Inst::Mov { dst, src, from, to } => {
                // A copy can skip the extension.
                let from = if from.size == to.size { Scalar { signed: false, ..from } } else { from };
                let r = if src == Opd::Imm(0) { ZR } else { X9 };
                if r != ZR {
                    self.opd(X9, src, from);
                }
                self.store(r, dst, to.size);
            }
            Inst::Copy { dst, src, size } => {
                let s = self.addr(src, ADDR_A);
                let d = self.addr(dst, ADDR_D);
                self.copy_regs(d, s, size);
            }
            Inst::Zero { dst, size } => {
                self.lea(X11, dst);
                self.zero(size);
            }
            Inst::Repeat { dst, elem, count } => {
                if count > 1 {
                    self.lea(X10, dst);
                    self.repeat(elem, count - 1);
                }
            }
            Inst::Lea { dst, src } => {
                self.lea(X9, src);
                self.store(X9, dst, 8);
            }
            Inst::Bin { op, ty, dst, a, b, site } => self.bin(op, ty, dst, a, b, site),
            Inst::Shift { left, ty, dst, a, b, amount, site } => {
                self.opd(X9, a, ty);
                self.opd(X10, b, amount);
                let in_range = matches!(b, Opd::Imm(n) if (0..ty.bits() as i64).contains(&n));
                if !in_range {
                    self.emit(rri(SUBS_IMM, ZR, X10, ty.bits(), false));
                    self.panic_if(Cond::Hs, site);
                }
                let op = if left { LSLV } else if ty.signed { ASRV } else { LSRV };
                self.emit(rrr(op, X9, X9, X10));
                self.store(X9, dst, ty.size);
            }
            Inst::Not { ty, dst, a } => {
                self.opd(X9, a, ty);
                self.emit(rrr(ORN, X9, ZR, X9));
                self.store(X9, dst, ty.size);
            }
            Inst::Cmp { cc, ty, dst, a, b } => {
                self.compare(a, b, ty);
                self.emit(cset(X9, cond(cc, ty.signed)));
                self.store(X9, dst, 1);
            }
            Inst::PtrAdd { dst, base, index, scale } => {
                self.opd(X9, base, Scalar::PTR);
                self.opd(X10, index, Scalar::PTR);
                if scale.is_power_of_two() {
                    // add x9, x9, x10, lsl #n
                    self.emit(rrr(ADD, X9, X9, X10) | scale.trailing_zeros() << 10);
                } else {
                    self.imm(X11, scale as i64);
                    self.emit(madd(X9, X10, X11, X9));
                }
                self.store(X9, dst, 8);
            }
            Inst::PanicIf { cc, ty, a, b, site } => {
                self.compare(a, b, ty);
                self.panic_if(cond(cc, ty.signed), site);
            }
            Inst::BranchIf { cc, ty, a, b, target } => {
                self.compare(a, b, ty);
                self.branch_to(cond(cc, ty.signed), target);
            }
            Inst::Jump(l) => {
                self.branches.push((self.here(), l));
                self.emit(B);
            }
            Inst::Label(l) => self.labels[l as usize] = self.here(),
            Inst::Call { callee, args, dst, size } => {
                self.call(callee, &f.args[args.0 as usize..args.1 as usize], dst, size);
            }
            Inst::Ret => {
                let (off, size) = f.ret;
                if size > 0 && size <= 16 {
                    self.load(0, Mem::frame(off), Scalar::PTR);
                    if size > 8 {
                        self.load(1, Mem::frame(off + 8), Scalar::PTR);
                    }
                }
                self.adjust_sp(ADD_IMM, ADD, frame);
                self.emit(POP_FP_LR);
                self.emit(RET);
            }
            Inst::Trap => self.emit(BRK),
        }
    }
    /// Zeroes `size` bytes at x11.
    fn zero(&mut self, size: u32) {
        if size >= 32 {
            self.emit(0x6F00_E400); // movi v0.2d, #0
            self.imm(COUNT, (size / 32) as i64);
            self.emit(q_pair(false, 0, 0, X11, 32));
            self.emit(rri(SUBS_IMM, COUNT, COUNT, 1, false));
            self.emit(with_imm19(b_cond(Cond::Ne as u32), -2));
        }
        let (mut off, mut left) = (0, size % 32);
        for n in [8u8, 8, 8, 4, 2, 1] {
            if left >= n as u32 {
                self.emit(ls_imm(false, n, false, ZR, X11, off));
                (off, left) = (off + n as u32, left - n as u32);
            }
        }
    }
    /// Copies forward from x10 to x10 + elem, `count` elements, so that the first element is replicated.
    fn repeat(&mut self, elem: u32, count: u32) {
        let unit = [8u8, 4, 2, 1].into_iter().find(|&n| elem % n as u32 == 0).unwrap();
        self.add_imm(X11, X10, elem);
        self.imm(COUNT, (elem / unit as u32) as i64 * count as i64);
        // ldr/str with post-increment by `unit`.
        let post = |load: bool, rt: Reg, rn: Reg| ls_unscaled(load, unit, false, rt, rn, unit as u32) | 1 << 10;
        self.emit(post(true, X9, X10));
        self.emit(post(false, X9, X11));
        self.emit(rri(SUBS_IMM, COUNT, COUNT, 1, false));
        self.emit(with_imm19(b_cond(Cond::Ne as u32), -3));
    }

    fn bin(&mut self, op: Op, ty: Scalar, dst: Mem, a: Opd, b: Opd, site: Option<Site>) {
        self.opd(X9, a, ty);
        let small = match b {
            Opd::Imm(v) if (0..4096).contains(&v) && matches!(op, Op::Add | Op::Sub) => Some(v as u32),
            _ => None,
        };
        if small.is_none() {
            self.opd(X10, b, ty);
        }
        match op {
            Op::Add | Op::Sub => {
                let add = op == Op::Add;
                self.emit(match small {
                    Some(n) => rri(if add { ADDS_IMM } else { SUBS_IMM }, X9, X9, n, false),
                    None => rrr(if add { ADDS } else { SUBS }, X9, X9, X10),
                });
                if let (Some(site), 8) = (site, ty.size) {
                    let c = match (ty.signed, add) {
                        (true, _) => Cond::Vs,
                        (false, true) => Cond::Hs,
                        (false, false) => Cond::Lo,
                    };
                    self.panic_if(c, site);
                }
            }
            Op::Mul => {
                if let (Some(site), 8) = (site, ty.size) {
                    self.emit(rrr(if ty.signed { SMULH } else { UMULH }, X11, X9, X10));
                    self.emit(rrr(MUL, X9, X9, X10));
                    self.emit(if ty.signed { subs_asr(ZR, X11, X9, 63) } else { rri(SUBS_IMM, ZR, X11, 0, false) });
                    self.panic_if(Cond::Ne, site);
                } else {
                    self.emit(rrr(MUL, X9, X9, X10));
                }
            }
            Op::Div | Op::Rem => {
                let site = site.unwrap();
                if !matches!(b, Opd::Imm(v) if v != 0) {
                    self.emit(rri(SUBS_IMM, ZR, X10, 0, false));
                    self.panic_if(Cond::Eq, site);
                }
                if ty.signed && !matches!(b, Opd::Imm(v) if v != -1) {
                    // MIN / -1: skip unless b == -1.
                    self.emit(rri(ADDS_IMM, ZR, X10, 1, false));
                    let skip = self.here();
                    self.emit(b_cond(Cond::Ne as u32));
                    self.imm(X11, i64::MIN >> (64 - ty.bits()));
                    self.emit(rrr(SUBS, ZR, X9, X11));
                    self.panic_if(Cond::Eq, site);
                    self.patch(skip, self.here());
                }
                let div = if ty.signed { SDIV } else { UDIV };
                if op == Op::Div {
                    self.emit(rrr(div, X9, X9, X10));
                } else {
                    self.emit(rrr(div, X11, X9, X10));
                    self.emit(msub(X9, X11, X10, X9));
                }
            }
            Op::And => self.emit(rrr(AND, X9, X9, X10)),
            Op::Or => self.emit(rrr(ORR, X9, X9, X10)),
            Op::Xor => self.emit(rrr(EOR, X9, X9, X10)),
        }
        // Narrow operands cannot overflow 64 bits, so the result must equal its own truncation.
        if let (Some(site), Op::Add | Op::Sub | Op::Mul, 1..=4) = (site, op, ty.size) {
            self.emit(cmp_ext(X9, X9, ty.size, ty.signed));
            self.panic_if(Cond::Ne, site);
        }
        self.store(X9, dst, ty.size);
    }
}

/// Bytes of stack arguments of a call.
fn stack_args(callee: Callee, args: &[Arg]) -> u32 {
    let (mut reg, mut stack) = (0, 0u32);
    for a in args {
        let (words, width) = match (*a, callee) {
            (Arg::Scalar(_, s), Callee::Extern(_)) => (1, s.size as u32),
            (Arg::Scalar(..), _) => (1, 8),
            (Arg::Agg(_, size), _) => (arg_words(size), 8),
        };
        for _ in 0..words {
            if reg < 8 {
                reg += 1;
            } else {
                stack = stack.next_multiple_of(width) + width;
            }
        }
    }
    stack
}
