//! Code that is made here and not by the generator: stubs, what a failing check calls, what catches panics.
use crate::unwind::kind;

/// Code that is made here: a stub for each import; the code that calls `rt_report`, which comes twice, for a panic and
/// from the middle on for `panic::locate`; then for panics that are caught the code around `main`, and from `TRY` on
/// `intrinsics_::attempt`.
pub(super) const STUB: usize = 12;
pub(super) const REPORT_CODE: usize = 288;
pub(super) const WRAPPERS: usize = 112;
pub(super) const TRY: usize = 32;
/// Where each of the two goes on when something was caught: its landing pad is so far from its beginning.
pub(super) const MAIN_PAD: u8 = 20;
pub(super) const TRY_PAD: u8 = 48;

/// Where the code is that is made here. It comes behind that of the program.
pub(super) struct Routines {
    pub stubs: usize,
    pub report: usize,
    pub wrappers: usize,
    /// The table for the unwinder.
    pub unwind_info: usize,
}

impl Routines {
    /// Their frames for the unwinder. The words are encodings of `__unwind_info`: 0x04 is a frame with x29, and 1 that
    /// it has x19 and x20 too. `catches`: are panics caught there?
    pub fn frames(&self, catches: bool) -> [(u32, u32, Vec<u8>); 4] {
        let catch = |pad| if catches { vec![kind::TRY, pad] } else { vec![] };
        [
            (self.stubs, 0, vec![]),
            (self.wrappers, 0x0400_0000, catch(MAIN_PAD)),
            (self.wrappers + TRY, 0x0400_0001, catch(TRY_PAD)),
            (self.unwind_info, 0, vec![]),
        ]
        .map(|x| (x.0 as u32, x.1, x.2))
    }
}

/// Machine code for a certain address, which so can say how far it is to others.
pub(super) struct Asm {
    pub at: usize,
    pub code: Vec<u32>,
}

impl Asm {
    pub fn new(at: usize) -> Asm {
        Asm { at, code: vec![] }
    }

    pub fn here(&self) -> usize {
        self.at + self.code.len() * 4
    }

    pub fn op(&mut self, instruction: u32) {
        self.code.push(instruction);
    }

    /// bl `to`
    pub fn call(&mut self, to: usize) {
        self.op(0x9400_0000 | jump(self.here(), to));
    }

    /// b `to`
    pub fn jump(&mut self, to: usize) {
        self.op(0x1400_0000 | jump(self.here(), to));
    }

    /// adrp `register`, `to`; the lower 12 bits are for the next instruction, see `low`.
    pub fn page(&mut self, register: u32, to: usize) {
        self.op(page(self.here(), to as u64) | register);
    }

    /// adrp r, `to`; add r, r, `to`
    pub fn address(&mut self, register: u32, to: usize) {
        self.page(register, to);
        self.op(0x9100_0000 | low(to) << 10 | register << 5 | register);
    }

    /// adrp r, `from`; ldr r, [r, `from`]
    pub fn load(&mut self, register: u32, from: usize) {
        self.page(register, from);
        self.op(0xf940_0000 | low(from) / 8 << 10 | register << 5 | register);
    }
}

/// The distance in an instruction `b` or `bl`: in instructions, 26 bits.
#[inline]
pub(super) fn jump(from: usize, to: usize) -> u32 {
    ((to as i64 - from as i64) / 4) as u32 & 0x3ff_ffff
}

/// `adrp x0, to` at `from`: the distance in units of 4096 bytes, its lowest two bits apart from the others.
#[inline]
pub(super) fn page(from: usize, to: u64) -> u32 {
    let pages = (to as i64 >> 12) - (from as i64 >> 12);
    0x9000_0000 | (pages as u32 & 3) << 29 | ((pages >> 2) as u32 & 0x7ffff) << 5
}

/// What `page` leaves out.
#[inline]
pub(super) fn low(to: usize) -> u32 {
    to as u32 & 4095
}

/// What `report_code` refers to.
pub(super) struct Report {
    pub rt_report: usize,
    pub table: usize,
    pub state: usize,
    /// For a panic: the fn that takes the message, and the one that goes on with it.
    pub message: usize,
    pub start: usize,
    /// For `panic::locate`: the pointer to `write`.
    pub write: usize,
    /// The stub of `abort`.
    pub abort: usize,
}

/// The code that a failing check calls, or `panic::locate` if `locates`. It calls `rt_report(registers, return address,
/// sp, table, write, state)`, whose last argument has 1 for `locate` and 2 for a panic besides the address.
pub(super) fn report_code(at: usize, locates: bool, r: &Report) -> Asm {
    let mut asm = Asm::new(at);
    // All registers go on the stack, each at 8 times its number, and at 31 a 0.
    asm.op(0xd104_43ff); // sub sp, sp, #272
    for i in (0..30).step_by(2) {
        asm.op(0xa900_03e0 | i << 15 | (i + 1) << 10 | i); // stp xi, xi+1, [sp, #8*i]
    }
    asm.op(0xa90f_7ffe); // stp x30, xzr, [sp, #240]
    asm.op(0x9100_03e0); // mov x0, sp
    asm.op(0xaa1e_03e1); // mov x1, x30
    asm.op(0x9104_43e2); // add x2, sp, #272
    let distance = (r.table - asm.here()) as u32;
    asm.op(0x1000_0003 | (distance & 3) << 29 | (distance >> 2) << 5); // adr x3, table
    if locates {
        asm.load(4, r.write);
    } else {
        asm.address(4, r.message);
    }
    // The state is at a multiple of 8, so that this only adds to the lower bits.
    asm.address(5, r.state + if locates { 1 } else { 2 });
    asm.call(r.rt_report);
    if locates {
        asm.op(0x3500_0080); // cbnz w0, to the call of `abort`
        asm.op(0xf940_7bfe); // ldr x30, [sp, #240]
        asm.op(0x9104_43ff); // add sp, sp, #272
        asm.op(0xd65f_03c0); // ret
    } else {
        // As if the check had called it: the registers of the caller again.
        asm.op(0xf940_7bfe); // ldr x30, [sp, #240]
        asm.op(0x9104_43ff); // add sp, sp, #272
        asm.jump(r.start);
    }
    asm.call(r.abort);
    debug_assert!(asm.code.len() * 4 <= REPORT_CODE / 2);
    asm
}

/// Calls the stub `end`, of `exit` or `abort`, with 101.
pub(super) fn end_program(asm: &mut Asm, end: usize) {
    asm.op(0x5280_0ca0); // mov w0, #101
    asm.call(end);
}

/// Calls `main` and gives what it returns. A panic that it lets out goes to `caught`, and 101 is given.
pub(super) fn around_main(at: usize, main: usize, caught: usize) -> Asm {
    let mut asm = Asm::new(at);
    asm.op(0xa9bf_7bfd); // stp x29, x30, [sp, #-16]!
    asm.op(0x9100_03fd); // mov x29, sp
    asm.call(main);
    asm.op(0xa8c1_7bfd); // 1: ldp x29, x30, [sp], #16
    asm.op(0xd65f_03c0); // ret
    debug_assert_eq!(asm.code.len() * 4, MAIN_PAD as usize);
    asm.call(caught);
    asm.op(0x5280_0ca0); // mov w0, #101
    asm.op(0x17ff_fffc); // b 1b
    asm
}

/// `attempt(f, data, caught)`: calls `f(data)`, and `caught(data, panic)` if that panics. Gives whether it has. Its
/// frame is that of glue.
pub(super) fn attempt(at: usize) -> Asm {
    let mut asm = Asm::new(at);
    asm.op(0xa9be_4ff4); // stp x20, x19, [sp, #-32]!
    asm.op(0xa901_7bfd); // stp x29, x30, [sp, #16]
    asm.op(0x9100_43fd); // add x29, sp, #16
    asm.op(0xaa01_03f3); // mov x19, x1
    asm.op(0xaa02_03f4); // mov x20, x2
    asm.op(0xaa00_03e8); // mov x8, x0
    asm.op(0xaa01_03e0); // mov x0, x1
    asm.op(0xd63f_0100); // blr x8
    asm.op(0x5280_0000); // mov w0, #0
    asm.op(0xa941_7bfd); // 1: ldp x29, x30, [sp, #16]
    asm.op(0xa8c2_4ff4); // ldp x20, x19, [sp], #32
    asm.op(0xd65f_03c0); // ret
    debug_assert_eq!(asm.code.len() * 4, TRY_PAD as usize);
    asm.op(0xaa00_03e1); // mov x1, x0
    asm.op(0xaa13_03e0); // mov x0, x19
    asm.op(0xd63f_0280); // blr x20
    asm.op(0x5280_0020); // mov w0, #1
    asm.op(0x17ff_fff9); // b 1b
    asm
}
