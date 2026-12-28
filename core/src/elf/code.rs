//! Code that is made here and not by the generator: the entry point, stubs, what a failing check calls.
use crate::{glob::NONE, memory::Stretch, unwind::kind};

/// Room for the code that calls `rt_report`, which comes twice: for a panic, and from the middle on for
/// `panic::locate`.
pub(super) const REPORT_CODE: usize = 384;

/// The code that catches panics: that around `main`, then from `TRY` on `intrinsics_::attempt`.
const WRAPPERS: usize = 96;
pub(super) const TRY: usize = 32;
/// Where each of the two goes on when something was caught: its landing pad is so far from its beginning.
pub(super) const MAIN_PAD: usize = 8;
pub(super) const TRY_PAD: usize = 28;
pub(super) const TRY_SIZE: usize = 48;

pub(super) const STUB: usize = 6;

/// Room for the entry point, and for each of `PARTS` that the program has.
const START: usize = 48;
pub(super) const PART: usize = 24;

/// Where the code is that is made here. It comes behind that of the program.
pub(super) struct Routines {
    /// A jump for each import: what code calls, and what has the address of the fn.
    pub stubs: usize,
    /// What checks call that fail, then what `panic::locate` calls and the table for both, if anything panics.
    pub report: usize,
    pub start: usize,
    /// For each of `PARTS` that the program has.
    pub parts: usize,
    /// `around_main`, and `attempt` at `TRY`.
    pub wrappers: usize,
    pub end: usize,
}

impl Routines {
    /// `report`: the size of what that needs. The first ones are at 0, see `moved`.
    pub fn new(imports: usize, report: usize, parts: usize, has_wrappers: bool) -> Routines {
        let at_report = imports * STUB;
        // 16 bytes are enough for what is there if nothing says why the program ends.
        let start = (at_report + 16 + report).next_multiple_of(8);
        let parts_end = start + START + parts * PART;
        let end = parts_end + if has_wrappers { WRAPPERS } else { 0 };
        Routines {
            stubs: 0,
            report: at_report,
            start,
            parts: start + START,
            wrappers: parts_end,
            end,
        }
    }

    pub fn moved(self, by: usize) -> Routines {
        Routines {
            stubs: self.stubs + by,
            report: self.report + by,
            start: self.start + by,
            parts: self.parts + by,
            wrappers: self.wrappers + by,
            end: self.end + by,
        }
    }

    /// Their frames for the unwinder. The panic routine, where it goes on with `__unwind_start`, has that of
    /// `push rbp; mov rbp, rsp`.
    pub fn frames(&self, is_freebsd: bool) -> Vec<(u32, u32, Vec<u8>)> {
        let catch = |pad: usize| {
            if is_freebsd {
                vec![kind::BSD, kind::TRY, pad as u8]
            } else {
                vec![kind::TRY, pad as u8]
            }
        };
        [
            (self.stubs, 0, vec![]),
            (self.report, 0x42, vec![]),
            (self.start, NONE, vec![]),
            (self.wrappers, 1 << 7, catch(MAIN_PAD)),
            (self.wrappers + TRY, 1 << 7 | 5, catch(TRY_PAD)),
            (self.wrappers + TRY + TRY_SIZE, 0, vec![]),
            (self.end, NONE, vec![]),
        ]
        .map(|x| (x.0 as u32, x.1, x.2))
        .into()
    }
}

/// Machine code for a certain address, which so can say how far it is to others.
pub(super) struct Asm {
    pub at: usize,
    pub bytes: Vec<u8>,
}

impl Asm {
    pub fn new(at: usize) -> Asm {
        Asm { at, bytes: vec![] }
    }

    pub fn op(&mut self, bytes: &[u8]) {
        self.bytes.extend(bytes);
    }

    /// An instruction that ends with the distance from behind it to `to`.
    pub fn op_to(&mut self, bytes: &[u8], to: usize) {
        self.op(bytes);
        let end = self.at + self.bytes.len() + 4;
        self.op(&(to as i32 - end as i32).to_le_bytes());
    }
}

/// push rbp; mov rbp, rsp; and rsp, -16; call `to`: goes on elsewhere, with a frame that the unwinder can walk.
pub(super) fn begin_unwinding(asm: &mut Asm, to: usize) {
    asm.op(&[0x55, 0x48, 0x89, 0xe5]);
    asm.op(&[0x48, 0x83, 0xe4, 0xf0]);
    asm.op_to(&[0xe8], to);
}

/// What `report_code` refers to.
pub(super) struct Report {
    pub rt_report: usize,
    pub table: usize,
    pub state: usize,
    /// For a panic: the fn that takes the message, and the one that goes on with it.
    pub message: usize,
    pub start: usize,
    /// For `panic::locate`: the pointers to these imports.
    pub write: usize,
    pub abort: usize,
}

/// The code that a failing check calls, or `panic::locate` if `locates`. It calls `rt_report(registers, return address,
/// rsp, table, write, state)`, whose last argument has 1 for `locate` and 2 for a panic besides the address.
pub(super) fn report_code(at: usize, locates: bool, r: &Report) -> Asm {
    let mut asm = Asm::new(at);
    // sub rsp, 136; then all registers but rsp go there, each at 8 times its number.
    asm.op(&[0x48, 0x81, 0xec, 136, 0, 0, 0]);
    for r in (0..16u8).filter(|r| *r != 4) {
        asm.op(&[0x48 | r >> 3 << 2, 0x89, 0x44 | (r & 7) << 3, 0x24, r * 8]);
    }
    asm.op(&[0x48, 0x89, 0xe7]); // mov rdi, rsp
    asm.op(&[0x48, 0x8b, 0xb4, 0x24, 136, 0, 0, 0]); // mov rsi, [rsp+136]
    asm.op(&[0x48, 0x8d, 0x94, 0x24, 144, 0, 0, 0]); // lea rdx, [rsp+144]
    asm.op(&[0x48, 0x89, 0xe3]); // mov rbx, rsp
    asm.op(&[0x48, 0x83, 0xe4, 0xf0]); // and rsp, -16
    asm.op_to(&[0x48, 0x8d, 0x0d], r.table); // lea rcx, [table]
    if locates {
        asm.op_to(&[0x4c, 0x8b, 0x05], r.write); // mov r8, [write]
    } else {
        asm.op_to(&[0x4c, 0x8d, 0x05], r.message); // lea r8, [message]
    }
    asm.op_to(&[0x4c, 0x8d, 0x0d], r.state + if locates { 1 } else { 2 }); // lea r9, [state + ..]
    asm.op_to(&[0xe8], r.rt_report);
    if locates {
        asm.op(&[0x85, 0xc0]); // test eax, eax
        asm.op(&[0x75, 16]); // jne to the last instruction
    }
    // The stack and rbx are as they were: `locate` returns, and a panic goes on as if the check had called it.
    asm.op(&[0x48, 0x89, 0xdc]); // mov rsp, rbx
    asm.op(&[0x48, 0x8b, 0x5c, 0x24, 24]); // mov rbx, [rsp+24]
    asm.op(&[0x48, 0x81, 0xc4, 136, 0, 0, 0]); // add rsp, 136
    if locates {
        asm.op(&[0xc3]); // ret
        asm.op_to(&[0xff, 0x15], r.abort); // call [abort]
    } else {
        begin_unwinding(&mut asm, r.start);
    }
    debug_assert!(asm.bytes.len() <= REPORT_CODE / 2, "{}", asm.bytes.len());
    asm
}

/// Calls `exit` or `abort`, whichever the pointer is to, with 101.
pub(super) fn end_program(asm: &mut Asm, end: usize) {
    // The stack may be misaligned: the trap can be in a fn that calls nothing.
    asm.op(&[0x48, 0x83, 0xe4, 0xf0]); // and rsp, -16
    asm.op(&[0xbf, 101, 0, 0, 0]); // mov edi, 101
    asm.op_to(&[0xff, 0x15], end);
}

/// Calls `main` and gives what it returns. A panic that it lets out goes to `caught`, and 101 is given.
pub(super) fn around_main(at: usize, main: usize, caught: usize) -> Asm {
    let mut asm = Asm::new(at);
    asm.op(&[0x50]); // push rax
    asm.op_to(&[0xe8], main);
    asm.op(&[0x59]); // 1: pop rcx
    asm.op(&[0xc3]); // ret
    debug_assert_eq!(asm.bytes.len(), MAIN_PAD);
    asm.op(&[0x48, 0x89, 0xc7]); // mov rdi, rax
    asm.op_to(&[0xe8], caught);
    asm.op(&[0xb8, 101, 0, 0, 0]); // mov eax, 101
    asm.op(&[0xeb, 0xef]); // jmp 1b
    asm
}

/// `attempt(f, data, caught)`: calls `f(data)`, and `caught(data, panic)` if that panics. Gives whether it has.
pub(super) fn attempt(at: usize) -> Asm {
    let mut asm = Asm::new(at);
    asm.op(&[0x53, 0x41, 0x54, 0x50]); // push rbx; push r12; push rax
    asm.op(&[0x48, 0x89, 0xf3]); // mov rbx, rsi
    asm.op(&[0x49, 0x89, 0xd4]); // mov r12, rdx
    asm.op(&[0x48, 0x89, 0xf8]); // mov rax, rdi
    asm.op(&[0x48, 0x89, 0xf7]); // mov rdi, rsi
    asm.op(&[0xff, 0xd0]); // call rax
    asm.op(&[0x31, 0xc0]); // xor eax, eax
    asm.op(&[0x59, 0x41, 0x5c, 0x5b, 0xc3]); // 1: pop rcx; pop r12; pop rbx; ret
    asm.bytes.resize(TRY_PAD, 0x90);
    asm.op(&[0x48, 0x89, 0xc6]); // mov rsi, rax
    asm.op(&[0x48, 0x89, 0xdf]); // mov rdi, rbx
    asm.op(&[0x41, 0xff, 0xd4]); // call r12
    asm.op(&[0xb8, 1, 0, 0, 0]); // mov eax, 1
    asm.op(&[0xeb, 0xe8]); // jmp 1b
    asm
}

/// Code of an image that was made when a fn was only declared goes through a pointer to it, which there is none of if
/// the fn is in the program after all: `call [rip + n]` becomes `call` with a prefix that does nothing, and
/// `mov r, [rip + n]` becomes `lea`. `field`: where n is.
pub(super) fn no_pointer(img: Stretch, field: usize) {
    match (img.byte(field - 2), img.byte(field - 1)) {
        (0xff, 0x15) => img.put(field - 2, &[0x67, 0xe8]),
        (0x8b, x) if x & 0xc7 == 5 => img.put(field - 2, &[0x8d]),
        _ => {}
    }
}

/// For an address that is a number `lea r, [rip + n]` becomes `mov r, n`. `field`: where n is.
pub(super) fn load_number(img: Stretch, field: usize) {
    let register = img.byte(field - 1) >> 3 & 7;
    img.put(field - 3, &[0x48 | img.byte(field - 3) >> 2 & 1, 0xc7, 0xc0 | register]);
}

/// The entry point on FreeBSD. It does what `crt1.o` does there; libraries since 14.0 have `__libc_start1` for this,
/// but programs for older ones have to do it themselves. rdi: argc, argv, envp; rsi: what the loader wants to have
/// called at the end. `atexit` and `exit`: the pointers to these.
pub(super) fn start_on_freebsd(at: usize, main: usize, atexit: usize, exit: usize) -> Asm {
    let mut asm = Asm::new(at);
    asm.op(&[0x31, 0xed]); // xor ebp, ebp
    asm.op(&[0x48, 0x89, 0xfb]); // mov rbx, rdi
    asm.op(&[0x48, 0x83, 0xe4, 0xf0]); // and rsp, -16
    asm.op(&[0x48, 0x89, 0xf7]); // mov rdi, rsi
    asm.op_to(&[0xff, 0x15], atexit); // call [atexit]
    asm.op(&[0x8b, 0x3b]); // mov edi, [rbx]
    asm.op(&[0x48, 0x8d, 0x73, 0x08]); // lea rsi, [rbx+8]
    asm.op(&[0x48, 0x8d, 0x54, 0xfe, 0x08]); // lea rdx, [rsi+rdi*8+8]
    asm.op_to(&[0xe8], main);
    asm.op(&[0x89, 0xc7]); // mov edi, eax
    asm.op_to(&[0xff, 0x15], exit); // call [exit]
    asm.op(&[0x0f, 0x0b]); // ud2
    asm
}

/// The entry point on Linux: `__libc_start_main(main, argc, argv, 0, 0, what the loader wants to have called at the
/// end, end of the stack)`. The two zeros are in place of `__libc_csu_init` and `__libc_csu_fini`, which a linker takes
/// from a static part of glibc before 2.34. Later ones do without them.
pub(super) fn start_on_linux(at: usize, main: usize, start_main: usize) -> Asm {
    let mut asm = Asm::new(at);
    asm.op(&[0x31, 0xed]); // xor ebp, ebp
    asm.op(&[0x49, 0x89, 0xd1]); // mov r9, rdx
    asm.op(&[0x5e]); // pop rsi
    asm.op(&[0x48, 0x89, 0xe2]); // mov rdx, rsp
    asm.op(&[0x48, 0x83, 0xe4, 0xf0]); // and rsp, -16
    asm.op(&[0x50, 0x54]); // push rax; push rsp
    asm.op(&[0x45, 0x31, 0xc0]); // xor r8d, r8d
    asm.op(&[0x31, 0xc9]); // xor ecx, ecx
    asm.op_to(&[0x48, 0x8d, 0x3d], main); // lea rdi, [main]
    asm.op_to(&[0xff, 0x15], start_main); // call [__libc_start_main]
    asm.op(&[0xf4]); // hlt
    asm
}
