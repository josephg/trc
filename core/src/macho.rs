//! Direct Mach-O executable writer (arm64 macOS), including the ad-hoc signature. No linker.
//!
//! The file, in the order of its bytes. Up to the large zeros a thing has the same offset in the file as in memory.
//!
//! - `__TEXT`, can be read and run: the header with the load commands; the code of the program; code that is made here,
//!   see `Routines`, and behind it the table for the unwinder; code of C libraries; constants without pointers.
//! - `__DATA`, can be written: a pointer for each import; what `rt_report` remembers; the pointer to the personality
//!   fn; data of C libraries; what each thread gets a copy of; all other data. Behind that, only in memory, large
//!   zeros.
//! - `__DWARF`, only with `-g`: the lines. Debuggers and the library look for them in the program, so it needs no
//!   `.dSYM` beside it.
//! - `__LINKEDIT`, for the loader: which pointers it has to fill in, the names of imports; the table of symbols; the
//!   signature.
use crate::{cg::*, glob::*, link::*, objs::*, par::par, undefined, unwind::*, util::*};
use std::sync::atomic::{AtomicUsize, Ordering::*};

const PAGE: usize = 0x4000;
/// Where the program is loaded, if the loader does not move it. Below that nothing is mapped, so that a pointer cut
/// off to 32 bits is never one.
const BASE: u64 = 0x1_0000_0000;

/// Room for the header in front of the code. `Code` keeps it free in front of its buffer, for ELF too, so that the
/// image can be built around the code, see `Site`.
pub const HEADER_ROOM: usize = 0x400;

/// Code that is made here: a stub for each import; the code that calls `rt_report`, which comes twice, for a panic and
/// from the middle on for `panic::locate`; then for panics that are caught the code around `main`, and from `TRY` on
/// `intrinsics_::attempt`.
const STUB: usize = 12;
const REPORT_CODE: usize = 288;
const WRAPPERS: usize = 112;
const TRY: usize = 32;
/// Where each of the two goes on when something was caught: its landing pad is so far from its beginning.
const MAIN_PAD: u8 = 20;
const TRY_PAD: u8 = 48;

/// The kinds of load commands, with the names of <mach-o/loader.h>.
mod lc {
    pub const SYMTAB: u32 = 2;
    pub const LOAD_DYLIB: u32 = 0xc;
    pub const ID_DYLIB: u32 = 0xd;
    pub const LOAD_DYLINKER: u32 = 0xe;
    pub const SEGMENT_64: u32 = 0x19;
    pub const UUID: u32 = 0x1b;
    pub const CODE_SIGNATURE: u32 = 0x1d;
    pub const BUILD_VERSION: u32 = 0x32;
    /// This bit: a loader that does not know the command must not run the program.
    const REQUIRED: u32 = 0x8000_0000;
    pub const RPATH: u32 = 0x1c | REQUIRED;
    pub const MAIN: u32 = 0x28 | REQUIRED;
    pub const DYLD_CHAINED_FIXUPS: u32 = 0x34 | REQUIRED;
}
/// Size of a segment command, and of each section in it.
const SEGMENT: u32 = 72;
const SECTION: u32 = 80;

/// Kinds of sections.
mod section {
    pub const REGULAR: u32 = 0;
    pub const INIT_FUNCS: u32 = 9;
    pub const THREAD_DATA: u32 = 0x11;
    pub const THREAD_VARS: u32 = 0x13;
    /// It has instructions, and nothing else.
    pub const CODE: u32 = 0x8000_0400;
    pub const DEBUG: u32 = 0x0200_0000;
}
/// What may be done with the bytes of a segment.
const READ: u32 = 1;
const READ_WRITE: u32 = 3;
const READ_RUN: u32 = 5;

/// Bytes that grow. Numbers are little-endian.
#[derive(Default)]
struct Bytes(Vec<u8>);

impl Bytes {
    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes())
    }

    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes())
    }

    fn u32s(&mut self, l: &[u32]) {
        for v in l {
            self.u32(*v);
        }
    }

    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes())
    }

    /// A name in a field of 16 bytes.
    fn name(&mut self, s: &str) {
        let mut b = [0u8; 16];
        b[..s.len()].copy_from_slice(s.as_bytes());
        self.0.extend(b)
    }
}

/// The load commands, which say what is in the file and what the loader is to do.
#[derive(Default)]
struct Commands {
    bytes: Bytes,
    count: u32,
}

impl Commands {
    fn add(&mut self, kind: u32, size: u32) -> &mut Bytes {
        self.count += 1;
        self.bytes.u32s(&[kind, size]);
        &mut self.bytes
    }

    /// One with a text behind the numbers `head`; the first of them is where the text begins.
    fn add_text(&mut self, kind: u32, head: &[u32], text: &str) {
        let size = 8 + head.len() * 4 + (text.len() + 1);
        let size = size.next_multiple_of(8);
        let end = self.bytes.0.len() + size;
        let b = self.add(kind, size as u32);
        b.u32s(head);
        b.0.extend(text.as_bytes());
        b.0.resize(end, 0);
    }

    fn load_library(&mut self, name: &str) {
        // Behind the place of the name: a time, then the version that it has and the oldest that would do, both 1.0.
        self.add_text(lc::LOAD_DYLIB, &[24, 2, 0x10000, 0x10000], name);
    }

    /// `sections`: how many of them are to follow.
    fn segment(&mut self, name: &str, memory: Extent, file: Extent, allowed: u32, sections: u32) {
        let b = self.add(lc::SEGMENT_64, SEGMENT + SECTION * sections);
        b.name(name);
        b.u64(memory.at);
        b.u64(memory.size);
        b.u64(file.at);
        b.u64(file.size);
        // At most, and at first; the sections; no flags.
        b.u32s(&[allowed, allowed, sections, 0]);
    }

    /// `at`: in the file. `align`: the power of two.
    fn section(&mut self, name: &str, segment: &str, memory: Extent, at: usize, align: u32, kind: u32) {
        let b = &mut self.bytes;
        b.name(name);
        b.name(segment);
        b.u64(memory.at);
        b.u64(memory.size);
        // Where its relocations are and how many: none, a program has no such.
        b.u32s(&[at as u32, align, 0, 0, kind, 0, 0, 0]);
    }
}

/// So many bytes from there on.
#[derive(Clone, Copy)]
struct Extent {
    at: u64,
    size: u64,
}

/// In the file.
fn file(at: usize, size: usize) -> Extent {
    Extent { at: at as u64, size: size as u64 }
}

/// In memory, of what has the offset `at` there.
fn memory(at: usize, size: usize) -> Extent {
    Extent { at: BASE + at as u64, size: size as u64 }
}

/// Machine code for a certain address, which so can say how far it is to others.
struct Asm {
    at: usize,
    code: Vec<u32>,
}

impl Asm {
    fn new(at: usize) -> Asm {
        Asm { at, code: vec![] }
    }

    fn here(&self) -> usize {
        self.at + self.code.len() * 4
    }

    fn op(&mut self, instruction: u32) {
        self.code.push(instruction);
    }

    /// bl `to`
    fn call(&mut self, to: usize) {
        self.op(0x9400_0000 | jump(self.here(), to));
    }

    /// b `to`
    fn jump(&mut self, to: usize) {
        self.op(0x1400_0000 | jump(self.here(), to));
    }

    /// adrp `register`, `to`; the lower 12 bits are for the next instruction, see `low`.
    fn page(&mut self, register: u32, to: usize) {
        self.op(page(self.here(), to as u64) | register);
    }

    /// adrp r, `to`; add r, r, `to`
    fn address(&mut self, register: u32, to: usize) {
        self.page(register, to);
        self.op(0x9100_0000 | low(to) << 10 | register << 5 | register);
    }

    /// adrp r, `from`; ldr r, [r, `from`]
    fn load(&mut self, register: u32, from: usize) {
        self.page(register, from);
        self.op(0xf940_0000 | low(from) / 8 << 10 | register << 5 | register);
    }
}

/// The distance in an instruction `b` or `bl`: in instructions, 26 bits.
#[inline]
fn jump(from: usize, to: usize) -> u32 {
    ((to as i64 - from as i64) / 4) as u32 & 0x3ff_ffff
}

/// `adrp x0, to` at `from`: the distance in units of 4096 bytes, its lowest two bits apart from the others.
#[inline]
fn page(from: usize, to: u64) -> u32 {
    let pages = (to as i64 >> 12) - (from as i64 >> 12);
    0x9000_0000 | (pages as u32 & 3) << 29 | ((pages >> 2) as u32 & 0x7ffff) << 5
}

/// What `page` leaves out.
#[inline]
fn low(to: usize) -> u32 {
    to as u32 & 4095
}

/// The install name of a library: of all its architectures, which have the same.
fn install_name(file: &[u8]) -> Option<String> {
    let number = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().unwrap()));
    // Several files in one, whose header is big-endian.
    if number(0)? == 0xcafe_babe_u32.swap_bytes() {
        let first = number(16)?.swap_bytes() as usize;
        return file.get(first..).filter(|_| first != 0).and_then(install_name);
    }
    if number(0)? != 0xfeed_facf {
        return None;
    }
    let mut at = 32;
    for _ in 0..number(16)? {
        let size = number(at + 4)? as usize;
        if number(at)? == lc::ID_DYLIB {
            let name = file.get(at + number(at + 8)? as usize..at + size)?;
            return Some(String::from_utf8_lossy(name.split(|c| *c == 0).next()?).into());
        }
        at += size;
    }
    None
}

/// What `report_code` refers to.
struct Report {
    rt_report: usize,
    table: usize,
    state: usize,
    /// For a panic: the fn that takes the message, and the one that goes on with it.
    message: usize,
    start: usize,
    /// For `panic::locate`: the pointer to `write`.
    write: usize,
    /// The stub of `abort`.
    abort: usize,
}

/// The code that a failing check calls, or `panic::locate` if `locates`. It calls `rt_report(registers, return address,
/// sp, table, write, state)`, whose last argument has 1 for `locate` and 2 for a panic besides the address.
fn report_code(at: usize, locates: bool, r: &Report) -> Asm {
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

/// Calls `main` and gives what it returns. A panic that it lets out goes to `caught`, and 101 is given.
fn around_main(at: usize, main: usize, caught: usize) -> Asm {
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
fn attempt(at: usize) -> Asm {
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

/// Where the code is that is made here. It comes behind that of the program.
struct Routines {
    stubs: usize,
    report: usize,
    wrappers: usize,
    /// The table for the unwinder.
    unwind_info: usize,
}

/// What the loader does to the pointers in `__DATA`: dyld_chained_fixups_header and what is behind it. The pointers of
/// a page are a chain: each has in it how far it is to the next one, and a table where the first of each page is.
/// `slots`: where the pointers are, in order, and their values, which get the distances. `imports`: for each where its
/// name begins in `names`, and whether the program can do without it.
fn chained_fixups(
    data: usize,
    pages: usize,
    slots: &mut [(usize, u64)],
    imports: &[(u32, bool)],
    names: &[u8],
    only_system: bool,
) -> Bytes {
    if pages > 0xffff {
        fail(0, "data segment too large");
    }
    const NONE_IN_PAGE: u16 = 0xffff;
    let page_of = |at: usize| (at - data) / PAGE;
    let mut first_in_page = vec![NONE_IN_PAGE; pages];
    for i in 0..slots.len() {
        let at = slots[i].0;
        let first = &mut first_in_page[page_of(at)];
        if *first == NONE_IN_PAGE {
            *first = (at % PAGE) as u16;
        }
        if let Some(next) = slots.get(i + 1).map(|x| x.0).filter(|next| page_of(*next) == page_of(at)) {
            slots[i].1 |= ((next - at) as u64 / 4) << 51;
        }
    }

    let mut b = Bytes::default();
    let starts = 32;
    let segment = 24; // counted from `starts`
    let segment_size = 22 + 2 * pages;
    let imports_at = align_up(starts + segment + segment_size, 4);
    let names_at = imports_at + 4 * imports.len();
    // Version, where the parts are, the imports in format 1 (32 bits each), names not compressed.
    b.u32s(&[0, starts as u32, imports_at as u32, names_at as u32, imports.len() as u32, 1, 0, 0]);
    // For each of the four segments where its table is.
    b.u32s(&[4, 0, 0, segment as u32, 0, 0]);
    debug_assert_eq!(b.0.len(), starts + segment);
    b.u32(segment_size as u32);
    b.u16(PAGE as u16);
    // DYLD_CHAINED_PTR_64_OFFSET: pointers count from the start of the program.
    b.u16(6);
    b.u64(data as u64);
    b.u32(0);
    b.u16(pages as u16);
    for x in first_in_page {
        b.u16(x);
    }
    b.0.resize(imports_at, 0);
    // All are in libSystem, the first library; with others, whichever has the name.
    let library = if only_system { 1 } else { 0xfe };
    for &(name, is_weak) in imports {
        b.u32(library | (is_weak as u32) << 8 | name << 9);
    }
    b.0.extend(names);
    b
}

/// The name of the program in its signature.
const IDENTIFIER: &[u8] = b"mini\0";
/// What is in front of the hashes, one of 32 bytes for each page: the header of the signature with an index of one
/// entry, the code directory, the name.
const SIGNATURE_HEAD: usize = 20 + CODE_DIRECTORY + IDENTIFIER.len();
const CODE_DIRECTORY: usize = 88;

/// Signs the image, whose signature is to be at `at`: hashes all pages in front of that. The system only runs signed
/// programs; this signature says nothing about who made it. `text_size`: of the segment with the code; `uuid`: where
/// that is, which has to be in the first page.
fn sign(img: &Img, at: usize, text_size: usize, uuid: usize, threads: usize) {
    let pages = at.div_ceil(PAGE);
    let hashes = at + SIGNATURE_HEAD;
    let size = SIGNATURE_HEAD + pages * 32;
    let mut bytes: Vec<u8> = vec![];
    // Unlike all else it is big-endian.
    let mut words = |l: &[u32]| bytes.extend(l.iter().flat_map(|v| v.to_be_bytes()));
    // The header: a signature with one entry, a code directory (kind 0) at 20.
    words(&[0xfade_0cc0, size as u32, 1, 0, 20]);
    // The code directory: its size, version, flags (ad-hoc, made by a linker).
    words(&[0xfade_0c02, (size - 20) as u32, 0x20400, 0x20002]);
    // Where the hashes and the name are, how many hashes of other things and of pages there are, how much is signed.
    words(&[(CODE_DIRECTORY + IDENTIFIER.len()) as u32, CODE_DIRECTORY as u32, 0, pages as u32, at as u32]);
    // The hashes have 32 bytes, SHA-256, of pages of 2^14 bytes.
    words(&[0x2002_000e]);
    // Four fields that are not used, and how much is signed in 64 bits, if that is more than 32 bits.
    words(&[0, 0, 0, 0, 0, 0]);
    // In 64 bits each: the beginning and size of the segment with the code, and that it is that of a program.
    words(&[0, 0, 0, text_size as u32, 0, 1]);
    bytes.extend(IDENTIFIER);
    debug_assert_eq!(bytes.len(), SIGNATURE_HEAD);
    // SAFETY, here and below: there is room for the signature behind `at`, and no two threads hash the same page.
    let put = |at: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(at), b.len()) };
    put(at, &bytes);

    // SAFETY: every arm64 Mac has the instructions for this, and on other CPUs it looks first.
    fn sha256<const N: usize>(pages: [&[u8]; N]) -> [[u8; 32]; N] {
        unsafe { crate::sha::sha256_lanes(pages) }
    }
    // Two pages at a time where that is possible: a CPU can work on both together. Says whether it did two.
    let page = |i: usize| unsafe { std::slice::from_raw_parts(img.0.add(i * PAGE), PAGE.min(at - i * PAGE)) };
    let hash = |i: usize| {
        if i + 1 < pages && page(i + 1).len() == PAGE {
            put(hashes + i * 32, sha256([page(i), page(i + 1)]).as_flattened());
            return true;
        }
        put(hashes + i * 32, &sha256([page(i)])[0]);
        false
    };
    let next = AtomicUsize::new(0);
    par(if pages < 16 { 1 } else { threads }, |_| loop {
        let i = next.fetch_add(2, Relaxed);
        if i >= pages {
            break;
        }
        if !hash(i) && i + 1 < pages {
            hash(i + 1);
        }
    });

    // The UUID is derived from the hashes of the pages, so it is the same for the same program. It is in the first
    // page, which is hashed again.
    let all = unsafe { std::slice::from_raw_parts(img.0.add(hashes), pages * 32) };
    put(uuid, &sha256([all])[0][..16]);
    put(hashes, &sha256([page(0)])[0]);
}

/// Lays out, relocates, hashes and returns the finished image as (pointer, length). First it is found out what the
/// program needs from elsewhere, for the number of imports decides where everything is. Then the tables are made that
/// say where things are, and at last all is written into the image, the code by several threads.
pub fn link<C: Gen>(g: &G, cgs: &[C], fnpos: &VArr<FnPlace, FnId>, mut o: Order, threads: usize) -> (*mut u8, usize) {
    let code_objects = std::mem::take(&mut o.code_objects);
    let (tries, core_panics, unwinds) = (o.tries, o.core_panics, o.unwinds);

    // ---- What the program imports. From here on an import is its number in `names`; the list only grows.

    let mut externs = externs(g, &o, false);
    drop_dead_imports(g, cgs, &o, fnpos, &code_objects, &mut externs);
    let (mut names, exit) = imports(g, &externs);
    let end_program = end_import(g, &mut names, exit);
    let strong = names.len();
    let statics = extern_statics(g, cgs, &o, &mut names);
    let weak = weak_imports(g, &statics, strong);
    let copied = thread_statics(g, &o);
    // The loader puts another fn there, which finds the copy of a thread.
    let bootstrap = (!copied.is_empty()).then(|| {
        names.push("_tlv_bootstrap");
        names.len() - 1
    });
    let mut panics = Panics::new(g, cgs, &o, &mut names);
    let native = native_libs(g, &install_name);
    let of_rust = names.len();
    let mut c_objects = Objects::load(
        g,
        &native.archives,
        std::mem::take(&mut o.c_files),
        &mut names,
        largest_align(g, &copied),
        &|_| true,
    );
    let imports = names.len();

    // Only the loader could tell of a name whether it is there, so few are asked for.
    let unsure_fns = externs.iter().filter(|f| !fn_exists(g, **f)).map(|f| g.number_of(*f));
    let unsure_statics = {
        let cells = g.cells_here().lock().unwrap();
        let is_unsure = |object: usize| cells.iter().any(|x| x.0 as usize == object && !static_exists(g, x.1));
        statics.iter().filter(|x| is_unsure(x.0)).map(|x| x.1).collect::<Vec<_>>()
    };
    let unsure_of_c = (of_rust..imports).filter(|i| !is_common(names[*i]));
    let is_open = |i: &usize| !weak.contains(i) && !c_objects.local.contains_key(i) && !names[*i].contains('@');
    let mut open: Vec<&str> = vec![];
    for i in unsure_fns.chain(unsure_statics).chain(unsure_of_c).filter(is_open) {
        number_in(&mut open, names[i]);
    }
    let mut native = native;
    if !open.is_empty() {
        let whole = undefined::Code { cgs, order: &o, places: fnpos };
        undefined::check(g, &whole, open, &mut native);
    }
    let libs = native.dynamic;

    // ---- Where everything is.

    let mut lib_commands = Commands::default();
    for l in &libs {
        lib_commands.load_library(l);
    }
    for r in &g.orders.link.rpath {
        lib_commands.add_text(lc::RPATH, &[12], r);
    }
    // Without libraries there is room for all in front of the code where that is made. What there may be more: a list
    // of fns, descriptors, what is copied and descriptors again.
    let has_c_data = c_objects.data != 0;
    let [to_call, _, _, c_thread, c_descriptors] = c_objects.calls;
    let more_sections = [to_call.1, c_descriptors.1, c_thread.1 | copied.len(), copied.len()]
        .iter()
        .filter(|x| **x != 0)
        .count();
    let more_room = if more_sections != 0 && (has_c_data || g.debug) {
        SECTION as usize * (more_sections + 1)
    } else {
        0
    };
    let header_room = align_up(HEADER_ROOM + lib_commands.bytes.0.len() + more_room, HEADER_ROOM);

    // What the unwinder reads comes behind the wrappers. It has an entry more for each part of the code that is made
    // here, and one for the end.
    let unwind_tables = (unwinds || o.walks).then(|| Tables::new(cgs, &o.batches, !unwinds));
    let unwind_room = unwind_tables.as_ref().map_or(0, |t| t.room(5));
    // 8 bytes are enough for what is there if nothing says why the program ends.
    let report_size = panics.as_ref().map_or(8, |p| p.size(REPORT_CODE)).next_multiple_of(16);
    let routines_size = imports * STUB
        + report_size
        + if unwind_tables.is_some() {
            (WRAPPERS + unwind_room).next_multiple_of(16)
        } else if tries || core_panics {
            WRAPPERS
        } else {
            0
        };
    // What the data begins with, counted from there.
    let state_at = imports * 8;
    let personality_at = state_at + panics.is_some() as usize * 8;
    let pointers_end = personality_at + unwinds as usize * 8;

    let room_for_c = if c_objects.text == 0 {
        0
    } else {
        c_objects.align + c_objects.text
    };
    let Place {
        thread,
        objects,
        batches,
        bases,
        batch_of,
        extra,
        constants,
        constants_end,
        data,
        data_end,
        file_end,
        memory_end,
        align,
        mut object_at,
    } = place(
        g,
        o,
        &code_objects,
        fnpos,
        Shape {
            header: header_room,
            stub: STUB,
            extra: routines_size + room_for_c,
            data_head: align_up(pointers_end, c_objects.align) + c_objects.data,
            page: PAGE,
            descriptor: 24,
            thread_statics: copied,
            thread_of_c: (c_thread.1, c_objects.tls),
        },
    );
    // The loader moves a program by any number of pages.
    if align > PAGE {
        fail(0, "unsupported: a static with an alignment of more than a page");
    }
    if c_objects.align > PAGE {
        fail(0, "unsupported: section of a C library with an alignment of more than a page");
    }
    // `bl` reaches 128 MB.
    if data > 120 << 20 {
        fail(0, "program too large for direct branches");
    }
    let routines = Routines {
        stubs: extra,
        report: extra + imports * STUB,
        wrappers: extra + imports * STUB + report_size,
        unwind_info: extra + imports * STUB + report_size + WRAPPERS,
    };
    c_objects.tb = align_up(extra + routines_size, c_objects.align);
    c_objects.db = data + align_up(pointers_end, c_objects.align);

    let pointer_to = |import: usize| data + import * 8;
    let stub_of = |import: usize| routines.stubs + import * STUB;
    let (state_at, personality_at) = (data + state_at, data + personality_at);
    for &(object, import) in &statics {
        object_at[object] = pointer_to(import) as u64;
    }

    let (batches, bases, batch_of) = (&batches[..], &bases[..], &batch_of[..]);
    let addresses = CodeAddresses { g, batches, bases, batch_of, fnpos, stubs: routines.stubs, stub: STUB };
    let code = |t: CodeRef| addresses.of(t);
    let unwinding = |i: usize| code(CodeRef::of_instance(g.unwind_fns[i].load(Relaxed)));

    // ---- The pointers that the loader fills in.

    // The loader looks for all imports, used or not: in place of those that are in the program after all, in a C
    // library, a name that there is.
    let mut name_table = vec![0u8];
    if !c_objects.local.is_empty() {
        name_table.extend(b"_exit\0");
    }
    let import_table: Vec<(u32, bool)> = names
        .iter()
        .enumerate()
        .map(|(i, name)| {
            if c_objects.local.contains_key(&i) {
                return (1, weak.contains(&i));
            }
            let at = name_table.len() as u32;
            name_table.push(b'_');
            name_table.extend(name.as_bytes());
            name_table.push(0);
            (at, weak.contains(&i))
        })
        .collect();

    let ours = |f: LinkedBits| own_address(g, f, fnpos, &code, &object_at);
    let address_of = |x: &Spot| match x {
        Spot::Sec(s, o) => c_objects.at(*s, *o),
        Spot::Own(f) => ours(*f),
        Spot::Zero => fail(0, "unsupported: symbol with a fixed address in a C library"),
    };
    // A pointer to an import, or to what is in the program under its name.
    let bind = |import: usize, add: i64| -> u64 {
        if let Some(x) = c_objects.local.get(&import) {
            return (address_of(x) + add) as u64;
        }
        if !(0..256).contains(&add) {
            fail(0, "unsupported: address far inside a static from an `extern` block in a constant");
        }
        1 << 63 | (add as u64) << 24 | import as u64
    };
    let mut slots: Vec<(usize, u64)> = (0..imports).map(|i| (pointer_to(i), bind(i, 0))).collect();
    for r in c_objects.rels.iter().filter(|r| r.kind == K::Abs) {
        let at = c_objects.at(r.sec, r.at as i64) as usize;
        // The distance to the next pointer is counted in units of 4 bytes.
        if at % 4 != 0 {
            fail(0, "unsupported: pointer in a C library that is not aligned");
        }
        let to = match &r.to {
            To::Import(i) => bind(*i, r.add),
            To::At(x) => (address_of(x) + r.add) as u64,
        };
        slots.push((at, to));
    }

    // What the loader leaves alone is written at the end: numbers that do not move.
    let mut numbers: Vec<(usize, u64)> = vec![];
    if let Some(bootstrap) = bootstrap {
        // Descriptors: a fn, a key that the loader makes, and where the static is among those of a thread.
        for &(object, at) in &thread.objects {
            let descriptor = object_at[object] as usize;
            slots.push((descriptor, bind(bootstrap, 0)));
            numbers.push((descriptor + 16, (at - thread.at) as u64));
        }
    }
    for &i in objects.iter().filter(|i| object_at[**i] != 0) {
        let from = thread.bytes(i, object_at[i]);
        for &(offset, to, add) in &g.ob(i).relocs {
            let (at, add) = (from + offset as usize, add as i32 as i64);
            if let Some(x) = statics.iter().find(|x| x.0 == to as usize) {
                slots.push((at, bind(x.1, add)));
                continue;
            }
            let to = object_at[to as usize];
            match number(to) {
                None => slots.push((at, to.wrapping_add_signed(add))),
                Some(n) => numbers.push((at, n.wrapping_add_signed(add))),
            }
        }
    }
    if unwinds {
        slots.push((personality_at, unwinding(part::PERSONALITY) as u64));
    }
    slots.sort_unstable();
    slots.dedup();
    let pages = (file_end - data) / PAGE;
    let fixups = chained_fixups(data, pages, &mut slots, &import_table, &name_table, libs.is_empty()).0;

    // ---- Behind the data: lines, tables for the loader, the table of symbols, the signature.

    let symbols = g.symbols.then(|| {
        let made_here = [
            (0, "__mh_execute_header"),
            (routines.stubs, "stubs"),
            (routines.report, "panicked"),
            (routines.wrappers, "start"),
            (routines.wrappers + TRY, "__rust_try"),
            (routines.unwind_info, ""),
        ];
        crate::symbols::symbols(g, batches, bases, batch_of, fnpos, &made_here, threads)
    });
    let lines = symbols
        .as_ref()
        .filter(|_| g.debug)
        .map(|s| crate::lines::tables(g, cgs, batches, bases, s, BASE, false, threads));
    let lines_size = lines.as_ref().map_or(0, |l| l.size());
    let fixups_at = align_up(file_end + lines_size, PAGE);
    let fixups_end = fixups_at + fixups.len();
    let symbols_at = align_up(fixups_end, 8);
    const SYMBOL: usize = 16;
    let symbol_count = symbols.as_ref().map_or(0, |s| s.n);
    let symbol_names_at = symbols_at + symbol_count * SYMBOL;
    let symbol_names_size = symbols.as_ref().map_or(0, |s| s.text);
    let signature_at = if symbol_count != 0 {
        symbol_names_at + symbol_names_size
    } else {
        fixups_end
    };
    let signature_at = align_up(signature_at, 16);
    let total = signature_at + SIGNATURE_HEAD + signature_at.div_ceil(PAGE) * 32;

    // ---- From here on all is written. First the load commands.

    let site = Site::new(cgs, batches, bases, total, threads);
    let img = Img(site.img.0);
    // SAFETY: all offsets are below `total`.
    let put = |at: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(at), b.len()) };
    let put_code = |asm: Asm| {
        for (i, x) in asm.code.iter().enumerate() {
            put(asm.at + i * 4, &x.to_le_bytes());
        }
    };

    let mut commands = Commands::default();
    commands.segment("__PAGEZERO", Extent { at: 0, size: BASE }, file(0, 0), 0, 0);
    let has_table = unwind_tables.is_some();
    commands.segment("__TEXT", memory(0, data), file(0, data), READ_RUN, 2 + has_table as u32);
    // Sections may not overlap: with tables this one ends in front of them, though code of C libraries comes behind.
    let code_end = if has_table { routines.unwind_info } else { constants };
    let code_extent = memory(header_room, code_end - header_room);
    commands.section("__text", "__TEXT", code_extent, header_room, 2, section::CODE);
    let constants_extent = memory(constants, constants_end - constants);
    commands.section("__const", "__TEXT", constants_extent, constants, 0, section::REGULAR);
    if has_table {
        let extent = memory(routines.unwind_info, unwind_room);
        commands.section("__unwind_info", "__TEXT", extent, routines.unwind_info, 2, section::REGULAR);
    }

    commands.segment(
        "__DATA",
        memory(data, memory_end - data),
        file(data, file_end - data),
        READ_WRITE,
        1 + more_sections as u32 + (more_sections != 0 && has_c_data) as u32,
    );
    let of_c = |(at, size): (usize, usize)| (c_objects.db + at, size);
    let lists = [
        ("__mod_init_func", of_c(to_call), 3, section::INIT_FUNCS),
        ("__thread_vars", of_c(c_descriptors), 3, section::THREAD_VARS),
        ("__thread_data", (thread.at, thread.size), thread.align.max(1).ilog2(), section::THREAD_DATA),
        ("__thread_vars", (thread.descriptors, thread.objects.len() * 24), 3, section::THREAD_VARS),
    ];
    let mut done = data;
    for (name, (at, size), align, kind) in lists.into_iter().filter(|x| x.1 .1 != 0) {
        // Without data of C libraries only pointers are in front, and there is no room for a section more.
        if done == data && has_c_data {
            commands.section("__data", "__DATA", memory(done, at - done), done, 3, section::REGULAR);
        }
        commands.section(name, "__DATA", memory(at, size), at, align, kind);
        done = at + size;
    }
    let rest = if done == data { "__data" } else { "__rest" };
    commands.section(rest, "__DATA", memory(done, data_end - done), done, 3, section::REGULAR);

    // In memory the zeros are in between.
    let moved = memory_end - file_end;
    if let Some(l) = &lines {
        let size = fixups_at - file_end;
        commands.segment("__DWARF", memory(file_end + moved, size), file(file_end, size), READ, 3);
        let mut at = file_end;
        for (name, size) in crate::lines::SECTIONS.iter().zip(l.sizes()) {
            commands.section(&format!("__{name}"), "__DWARF", memory(at + moved, size), at, 0, section::DEBUG);
            at += size;
        }
    }
    let size = total - fixups_at;
    let linkedit = memory(fixups_at + moved, align_up(size, PAGE));
    commands.segment("__LINKEDIT", linkedit, file(fixups_at, size), READ, 0);

    commands
        .add(lc::DYLD_CHAINED_FIXUPS, 16)
        .u32s(&[fixups_at as u32, fixups.len() as u32]);
    commands.add_text(lc::LOAD_DYLINKER, &[12], "/usr/lib/dyld");
    let main = commands.add(lc::MAIN, 24);
    main.u64(if unwinds {
        routines.wrappers
    } else {
        code(CodeRef::of_fn(g.main.peek().unwrap()))
    } as u64);
    main.u64(g.orders.link.stack.unwrap_or(0).next_multiple_of(PAGE as u64));
    commands.load_library("/usr/lib/libSystem.B.dylib");
    commands.bytes.0.extend(&lib_commands.bytes.0);
    commands.count += lib_commands.count;
    // `sign` fills it in. It is behind the header of 32 bytes and the numbers of this command.
    let uuid_at = 32 + commands.bytes.0.len() + 8;
    commands.add(lc::UUID, 24).u32s(&[0; 4]);
    // For macOS, from version 11.0 on, made for that too, by no tool that is to be told.
    commands.add(lc::BUILD_VERSION, 24).u32s(&[1, 11 << 16, 11 << 16, 0]);
    let signature = [signature_at as u32, (total - signature_at) as u32];
    commands.add(lc::CODE_SIGNATURE, 16).u32s(&signature);
    if symbol_count != 0 {
        let table = [symbols_at, symbol_count, symbol_names_at, symbol_names_size].map(|x| x as u32);
        commands.add(lc::SYMTAB, 24).u32s(&table);
    }

    // 64 bits, arm64, a program; for the linker of the system (position-independent, names with their library, nothing
    // undefined), and MH_HAS_TLV_DESCRIPTORS.
    let flags = 0x0020_0085 | if thread.size != 0 { 1 << 23 } else { 0 };
    let mut header = Bytes::default();
    header.u32s(&[0xfeed_facf, 0x0100_000c, 0, 2, commands.count, commands.bytes.0.len() as u32, flags, 0]);
    header.0.extend(&commands.bytes.0);
    assert!(header.0.len() <= header_room);
    put(0, &header.0);

    // ---- The code that is made here.

    for i in 0..imports {
        let mut stub = Asm::new(stub_of(i));
        stub.load(16, pointer_to(i));
        stub.op(0xd61f_0200); // br x16
        put_code(stub);
    }
    if let Some(p) = &mut panics {
        let table = routines.report + REPORT_CODE;
        p.table.place(bases, table);
        put(table, &p.table.b);
        let report = Report {
            rt_report: code(p.report),
            table,
            state: state_at,
            message: unwinding(part::MESSAGE),
            start: unwinding(part::START),
            write: pointer_to(p.write),
            abort: stub_of(p.abort),
        };
        put_code(report_code(routines.report, false, &report));
        put_code(report_code(routines.report + REPORT_CODE / 2, true, &report));
    } else {
        let mut asm = Asm::new(routines.report);
        if core_panics {
            asm.jump(unwinding(part::START));
        } else {
            asm.op(0x5280_0ca0); // mov w0, #101
            asm.call(stub_of(end_program));
        }
        put_code(asm);
    }
    if tries {
        put_code(attempt(routines.wrappers + TRY));
    }
    if unwinds {
        put_code(around_main(routines.wrappers, code(CodeRef::of_fn(g.main.peek().unwrap())), unwinding(part::MAIN)));
    }
    if let Some(tables) = unwind_tables {
        let catch = |pad| if unwinds { vec![kind::TRY, pad] } else { vec![] };
        // The words are encodings of `__unwind_info`: 0x04 is a frame with x29, and 1 that it has x19 and x20 too.
        let frames = [
            (routines.stubs, 0, vec![]),
            (routines.wrappers, 0x0400_0000, catch(MAIN_PAD)),
            (routines.wrappers + TRY, 0x0400_0001, catch(TRY_PAD)),
            (routines.unwind_info, 0, vec![]),
        ]
        .map(|x| (x.0 as u32, x.1, x.2));
        let table =
            tables
                .place(bases, &frames, data as u32)
                .compact(routines.unwind_info, personality_at as u32, &code);
        if table.len() > unwind_room {
            fail(0, "internal: tables for the unwinder");
        }
        put(routines.unwind_info, &table);
    }

    // ---- Data, and the pointers in it.

    for &i in &objects {
        // Large zeros are behind the end of the file.
        if object_at[i] != 0 && object_at[i] < file_end as u64 {
            put(thread.bytes(i, object_at[i]), &g.ob(i).bytes);
        }
    }
    for (at, n) in &numbers {
        put(*at, &n.to_le_bytes());
    }
    c_objects.put(img.0, &ours, &|i| stub_of(i) as i64, &|i| pointer_to(i) as i64);
    for (at, value) in &slots {
        put(*at, &value.to_le_bytes());
    }
    put(fixups_at, &fixups);

    // ---- The code: each batch is copied to its place, then what it refers to is filled in.

    each_batch(threads, bases, |i| {
        let b = &batches[i];
        let begin = site.copy(cgs, b, i, bases[i]);
        for r in b.relocs(cgs) {
            let offset = (r.at - b.start) as usize;
            let at = bases[i] + offset;
            // SAFETY: the offset is within the batch, for which there is room in the image, and only this thread
            // writes it. Whoever takes an address has made two instructions for it, `adrp` and `add`.
            unsafe {
                let field = begin.add(offset) as *mut u32;
                let put_address = |to: usize| {
                    *field |= page(at, to as u64);
                    *field.add(1) |= low(to) << 10;
                };
                match r.refers_to() {
                    RelocTarget::Code(x) => *field |= jump(at, code(x)),
                    RelocTarget::Address(x) => put_address(code(x)),
                    RelocTarget::Object(x) => match number(object_at[x]) {
                        None => put_address(object_at[x] as usize),
                        // `movz r, n` and a `nop`: it is a power of two, so all its bits are in one half.
                        Some(n) => {
                            let n = n as u32;
                            let high = (n >> 16 != 0) as u32;
                            *field = 0xd280_0000 | *field & 31 | high << 21 | (n >> (16 * high)) << 5;
                            *field.add(1) = 0xd503_201f;
                        }
                    },
                    RelocTarget::Routine(k) => {
                        let to = match k {
                            ROUTINE_PANIC => routines.report,
                            ROUTINE_LOCATE => routines.report + REPORT_CODE / 2,
                            _ => routines.wrappers + TRY,
                        };
                        *field |= jump(at, to);
                    }
                }
            }
        }
    });

    if let Some(l) = &lines {
        l.write(&img, file_end, threads);
    }
    if let Some(s) = &symbols {
        s.write(&img, symbols_at, symbol_names_at, threads, |x, name| {
            // A local symbol in the first section: the name, what it is, the section, two bytes 0, the address.
            let mut e = [0u8; SYMBOL];
            e[..4].copy_from_slice(&name.to_le_bytes());
            (e[4], e[5]) = (0xe, 1);
            e[8..].copy_from_slice(&(BASE + x.at as u64).to_le_bytes());
            e
        });
    }
    // Last, as it hashes all of this.
    sign(&img, signature_at, data, uuid_at, threads);
    (img.0, total)
}
