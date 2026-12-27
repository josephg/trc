//! Direct ELF executable writer (x86-64 Linux, dynamically linked with glibc, and x86-64 FreeBSD). No linker, and
//! nothing of the target is needed here: symbols are looked up by name and version when the program starts. What
//! differs between the two is in `Os` and behind `is_freebsd`.
//!
//! The file, in the order of its bytes. In the first two parts a thing has the same offset in the file as in memory, so
//! that the code below has only one number for both; the third has two, `tables_offset` and `tables_address`.
//!
//! - Can be read and run: headers; the code of the program; `Routines`, code that is made here; texts and other
//!   constants without pointers.
//! - Can be written: a pointer for each import; `.dynamic`; the variables of `Os::vars`; what `rt_report` remembers;
//!   data of C libraries; what each thread gets a copy of; all other data. Behind that, only in memory, large zeros.
//! - Can be read: tables for the loader and for the unwinder.
//! - Not loaded, and only with a table of symbols: that, the names of the sections, what `-g` adds, section headers.
use crate::{cg::*, glob::*, link::*, objs::*, undefined, unwind::*, util::*};
use std::sync::atomic::Ordering::*;

const PAGE: usize = 0x1000;

/// A fn that is not in the libraries themselves: its name, the import that does it, and what comes before the jump
/// there.
type Part = (&'static str, &'static str, &'static [u8]);

struct Os {
    /// The loader, with a 0 behind it.
    interp: &'static [u8],
    libs: &'static Names,
    libc: &'static str,
    parts: &'static [Part],
    /// What the entry point calls first. It is an import, as `exit` is.
    start: &'static str,
    /// Variables that a program has to define itself, for libc.
    vars: &'static [&'static str],
}

static LINUX: Os = Os {
    interp: b"/lib64/ld-linux-x86-64.so.2\0",
    libs: &GLIBC,
    libc: "libc.so.6",
    parts: &PARTS,
    start: "__libc_start_main",
    vars: &[],
};

static FREEBSD: Os = Os {
    interp: b"/libexec/ld-elf.so.1\0",
    libs: &FBSD,
    libc: "libc.so.7",
    parts: &[],
    start: "atexit",
    // `crt1.o` defines these two, not libc, which refers to them (libc does not even load without them). The loader
    // fills them in.
    vars: &["environ", "__progname"],
};

/// Libraries of FreeBSD that std and the crate libc name in any case: a program needs one only if it imports something
/// that this one has.
pub const BSD: [(&str, &str); 6] = [
    ("execinfo", "libexecinfo.so.1"),
    ("kvm", "libkvm.so.7"),
    ("memstat", "libmemstat.so.3"),
    ("procstat", "libprocstat.so.1"),
    ("devstat", "libdevstat.so.7"),
    ("util", "libutil.so.9"),
];

/// The library of FreeBSD that has `name` without being in the table with versions: one of `BSD`, or one of the others
/// with a private name.
fn more_of_freebsd(name: &str) -> Option<&'static str> {
    // For each library a line that begins with it.
    let mut lines = include_str!("fbsd_more.txt").lines().filter_map(|l| l.split_once(' '));
    lines.find(|l| l.1.split(' ').any(|n| n == name)).map(|l| l.0)
}

/// What makes a file one of FreeBSD's for the kernel and the loader, as in `crt1.o`: for which release it was made
/// (`__FreeBSD_version`). It switches old behaviour on; 12.0 is the first without any that concerns a program. An
/// administrator can forbid files for a later release than the running one.
const NOTE: [u32; 6] = [8, 4, 1, u32::from_le_bytes(*b"Free"), u32::from_le_bytes(*b"BSD\0"), 1200086];

/// What glibc 2.17 has, made by tools/glibc.py: files with versions on the first line, then each name with the place of
/// its own there, sorted. A reference has to say its version: without one it gets the oldest, which may be something
/// else (the old `pthread_cond_t` is smaller, the old `realpath` wants a buffer), or with a later glibc one that has
/// changed since.
static GLIBC: Names = Names { text: GLIBC_TEXT, lines: &lines::<{ GLIBC_N }>(GLIBC_TEXT) };
static FBSD: Names = Names { text: FBSD_TEXT, lines: &lines::<{ FBSD_N }>(FBSD_TEXT) };
const GLIBC_TEXT: &str = include_str!("glibc.txt");
const GLIBC_N: usize = count(GLIBC_TEXT);
const FBSD_TEXT: &str = include_str!("fbsd.txt");
const FBSD_N: usize = count(FBSD_TEXT);

struct Names {
    text: &'static str,
    /// Where the lines behind the first begin, and the end. Made when the compiler is, so that nothing has to be read
    /// through when it runs.
    lines: &'static [u32],
}

const fn count(t: &str) -> usize {
    let (t, mut n, mut i) = (t.as_bytes(), 0, 0);
    while i < t.len() {
        if t[i] == b'\n' {
            n += 1;
        }
        i += 1;
    }
    n
}

const fn lines<const N: usize>(t: &str) -> [u32; N] {
    let (t, mut l, mut n, mut i) = (t.as_bytes(), [0; N], 0, 0);
    while i < t.len() {
        if t[i] == b'\n' {
            l[n] = i as u32 + 1;
            n += 1;
        }
        i += 1;
    }
    l
}

/// Does the C library of the system have `name`? Most who import it are in std, which linkers find behind the static
/// libraries: so it takes no object file out of one of these.
pub fn of_system(g: &G, name: &str) -> bool {
    match g.target.os {
        "linux" => version(&GLIBC, name).is_some(),
        "freebsd" => version(&FBSD, name).is_some(),
        _ => false,
    }
}

/// File and version of a name. `None` if it is newer than the table or not of the system's libraries: then any library
/// that the program has at the start will do. `list`: that table, for FreeBSD 14.4 made by tools/fbsd.py.
fn version(list: &'static Names, name: &str) -> Option<(&'static str, &'static str)> {
    let text = list.text.as_bytes();
    let (mut low, mut high) = (0, list.lines.len() - 1);
    while low < high {
        let middle = (low + high) / 2;
        // Behind the name there are a space, a character for its place in the first line, and the end of the line.
        let (begin, end) = (list.lines[middle] as usize, list.lines[middle + 1] as usize - 3);
        match text[begin..end].cmp(name.as_bytes()) {
            std::cmp::Ordering::Less => low = middle + 1,
            std::cmp::Ordering::Greater => high = middle,
            std::cmp::Ordering::Equal => {
                let place = (text[end + 1] - b'!') as usize;
                let first_line = &list.text[..list.lines[0] as usize - 1];
                return first_line.split(' ').nth(place).unwrap().split_once(':');
            }
        }
    }
    None
}

/// Names that a static part of glibc has for programs, by means of others: those have one argument more, a number, in
/// front of the others or behind them.
const PARTS: [Part; 11] = {
    // `1` is the version of `struct stat` that is meant. It comes first, so each other argument moves on by a register.
    // mov rdx, rsi; mov rsi, rdi; mov edi, 1
    const STAT: &[u8] = &[0x48, 0x89, 0xf2, 0x48, 0x89, 0xfe, 0xbf, 1, 0, 0, 0];
    // mov r8d, ecx; mov rcx, rdx; mov rdx, rsi; mov esi, edi; mov edi, 1
    const AT: &[u8] = &[0x41, 0x89, 0xc8, 0x48, 0x89, 0xd1, 0x48, 0x89, 0xf2, 0x89, 0xfe, 0xbf, 1, 0, 0, 0];
    [
        ("atexit", "__cxa_atexit", &[0x31, 0xf6, 0x31, 0xd2]), // xor esi, esi; xor edx, edx
        ("at_quick_exit", "__cxa_at_quick_exit", &[0x31, 0xf6]), // xor esi, esi
        ("pthread_atfork", "__register_atfork", &[0x31, 0xc9]), // xor ecx, ecx
        ("stat", "__xstat", STAT),
        ("lstat", "__lxstat", STAT),
        ("fstat", "__fxstat", STAT),
        ("stat64", "__xstat64", STAT),
        ("lstat64", "__lxstat64", STAT),
        ("fstat64", "__fxstat64", STAT),
        ("fstatat", "__fxstatat", AT),
        ("fstatat64", "__fxstatat64", AT),
    ]
};

/// The name by which a library `file` wants to be loaded (`DT_SONAME`): empty if it has none, `None` if it is no
/// library for x86-64.
fn soname(file: &[u8]) -> Option<String> {
    let word = |at: usize| Some(u64::from_le_bytes(file.get(at..at + 8)?.try_into().unwrap()) as usize);
    if file.get(..6)? != b"\x7fELF\x02\x01" || file.get(18..20)? != EM_X86_64.to_le_bytes() {
        return None;
    }

    struct Segment {
        kind: u32,
        offset: usize,
        address: usize,
        size: usize,
    }
    let (first, count) = (word(32)?, word(56)? & 0xffff);
    let segments: Vec<Segment> = (0..count)
        .map(|i| {
            let at = first + i * PROGRAM_HEADER;
            Some(Segment {
                kind: word(at)? as u32,
                offset: word(at + 8)?,
                address: word(at + 16)?,
                size: word(at + 32)?,
            })
        })
        .collect::<Option<_>>()?;

    let dynamic = segments.iter().find(|s| s.kind == pt::DYNAMIC)?;
    let entry = |what: u64| {
        let mut entries = (0..dynamic.size / 16).map(|i| dynamic.offset + i * 16);
        entries.find(|at| word(*at) == Some(what as usize)).and_then(|at| word(at + 8))
    };
    let Some(name) = entry(dt::SONAME) else {
        return Some(String::new());
    };

    // The table of strings is given by its address: which part of the file is loaded there?
    let strings = entry(dt::STRTAB)?;
    let loaded = |s: &&Segment| s.kind == pt::LOAD && (s.address..s.address + s.size).contains(&strings);
    let from = segments.iter().find(loaded)?;
    let name = file
        .get(strings - from.address + from.offset + name..)?
        .split(|c| *c == 0)
        .next()?;
    Some(String::from_utf8_lossy(name).into())
}

/// The hash of a name that ELF prescribes, here for those of versions.
fn hash(s: &str) -> u32 {
    let mut h = 0u32;
    for c in s.bytes() {
        h = (h << 4).wrapping_add(c as u32);
        let g = h & 0xf000_0000;
        h = (h ^ g >> 24) & !g;
    }
    h
}

/// Room for the code that calls `rt_report`, which comes twice: for a panic, and from the middle on for
/// `panic::locate`.
const REPORT_CODE: usize = 384;

/// The code that catches panics: that around `main`, then from `TRY` on `intrinsics_::attempt`.
const WRAPPERS: usize = 96;
const TRY: usize = 32;
/// Where each of the two goes on when something was caught: its landing pad is so far from its beginning.
const MAIN_PAD: usize = 8;
const TRY_PAD: usize = 28;
const TRY_SIZE: usize = 48;

const STUB: usize = 6;

/// Room for the entry point, and for each of `PARTS` that the program has.
const START: usize = 48;
const PART: usize = 24;

// ---- The numbers of the format, with the names that <elf.h> has for them.

const ET_DYN: u16 = 3;
const EM_X86_64: u16 = 62;
const HEADER: usize = 64;

/// What a program header is about. The loader maps `LOAD`, and is told by the others where in there something is.
mod pt {
    pub const LOAD: u32 = 1;
    pub const DYNAMIC: u32 = 2;
    pub const INTERP: u32 = 3;
    pub const NOTE: u32 = 4;
    pub const PHDR: u32 = 6;
    pub const TLS: u32 = 7;
    pub const GNU_EH_FRAME: u32 = 0x6474_e550;
    pub const GNU_STACK: u32 = 0x6474_e551;

    /// Flags.
    pub const X: u32 = 1;
    pub const W: u32 = 2;
    pub const R: u32 = 4;
}

struct ProgramHeader {
    kind: u32,
    flags: u32,
    offset: usize,
    address: usize,
    file_size: usize,
    size: usize,
    align: usize,
}

const PROGRAM_HEADER: usize = 56;

impl ProgramHeader {
    /// Of something that is in the file as it is in memory.
    fn new(kind: u32, flags: u32, offset: usize, address: usize, size: usize, align: usize) -> Self {
        ProgramHeader { kind, flags, offset, address, file_size: size, size, align }
    }

    fn write(&self, out: &mut Vec<u8>) {
        out.extend(self.kind.to_le_bytes());
        out.extend(self.flags.to_le_bytes());
        // The address is there twice: the second is a physical one, which only means something to firmware.
        for x in [self.offset, self.address, self.address, self.file_size, self.size, self.align] {
            out.extend((x as u64).to_le_bytes());
        }
    }
}

mod sh {
    pub const PROGBITS: u32 = 1;
    pub const SYMTAB: u32 = 2;
    pub const STRTAB: u32 = 3;
    pub const RELA: u32 = 4;
    pub const HASH: u32 = 5;
    pub const DYNAMIC: u32 = 6;
    pub const NOTE: u32 = 7;
    pub const NOBITS: u32 = 8;
    pub const DYNSYM: u32 = 11;
    pub const GNU_VERNEED: u32 = 0x6fff_fffe;
    pub const GNU_VERSYM: u32 = 0x6fff_ffff;

    /// Flags.
    pub const WRITE: u64 = 1;
    pub const ALLOC: u64 = 2;
    pub const EXEC: u64 = 4;
    pub const MERGE: u64 = 0x10;
    pub const STRINGS: u64 = 0x20;
    pub const THREAD: u64 = 0x400;
}

#[derive(Default)]
struct SectionHeader {
    /// Where the name is among those of the sections.
    name: u32,
    kind: u32,
    flags: u64,
    address: usize,
    offset: usize,
    size: usize,
    /// The number of another section that this one refers to, and one more number whose meaning depends on the kind.
    link: u32,
    info: u32,
    align: usize,
    entry_size: usize,
}

const SECTION_HEADER: usize = 64;

impl SectionHeader {
    fn words(&self) -> [u64; SECTION_HEADER / 8] {
        [
            self.name as u64 | (self.kind as u64) << 32,
            self.flags,
            self.address as u64,
            self.offset as u64,
            self.size as u64,
            self.link as u64 | (self.info as u64) << 32,
            self.align as u64,
            self.entry_size as u64,
        ]
    }
}

/// What the entries of the table `.dynamic` say.
mod dt {
    pub const NULL: u64 = 0;
    pub const NEEDED: u64 = 1;
    pub const HASH: u64 = 4;
    pub const STRTAB: u64 = 5;
    pub const SYMTAB: u64 = 6;
    pub const RELA: u64 = 7;
    pub const RELASZ: u64 = 8;
    pub const RELAENT: u64 = 9;
    pub const STRSZ: u64 = 10;
    pub const SYMENT: u64 = 11;
    pub const SONAME: u64 = 14;
    pub const INIT_ARRAY: u64 = 25;
    pub const FINI_ARRAY: u64 = 26;
    pub const INIT_ARRAYSZ: u64 = 27;
    pub const FINI_ARRAYSZ: u64 = 28;
    pub const RUNPATH: u64 = 29;
    pub const PREINIT_ARRAY: u64 = 32;
    pub const PREINIT_ARRAYSZ: u64 = 33;
    pub const VERSYM: u64 = 0x6fff_fff0;
    pub const FLAGS_1: u64 = 0x6fff_fffb;
    pub const VERNEED: u64 = 0x6fff_fffe;
    pub const VERNEEDNUM: u64 = 0x6fff_ffff;

    /// A flag of `FLAGS_1`: the file is a program, although it can be anywhere in memory like a library.
    pub const PIE: u64 = 0x0800_0000;
}

/// What the loader does for a pointer: `[address, what, number]`. `R_NONE` leaves it 0.
type Relocation = [u64; 3];
const R_NONE: u64 = 0;
/// The address of a symbol, whose number is in the upper half, and the number are added.
const R_64: u64 = 1;

/// The address of a symbol; the number is not looked at.
const R_GLOB_DAT: u64 = 6;
/// The number is an address in the file; where the file is in memory is added.
const R_RELATIVE: u64 = 8;

/// The entry for import `i` in `.dynsym`, which begins with an empty one.
fn symbol(i: usize) -> u64 {
    (i as u64 + 1) << 32
}

const SYMBOL: usize = 24;

/// Machine code for a certain address, which so can say how far it is to others.
struct Asm {
    at: usize,
    bytes: Vec<u8>,
}

impl Asm {
    fn new(at: usize) -> Asm {
        Asm { at, bytes: vec![] }
    }

    fn op(&mut self, bytes: &[u8]) {
        self.bytes.extend(bytes);
    }

    /// An instruction that ends with the distance from behind it to `to`.
    fn op_to(&mut self, bytes: &[u8], to: usize) {
        self.op(bytes);
        let end = self.at + self.bytes.len() + 4;
        self.op(&(to as i32 - end as i32).to_le_bytes());
    }
}

/// The libraries to load and the versions of names that the program asks them for.
struct Versions<'a> {
    /// For each library its versions.
    files: Vec<(&'a str, Vec<&'a str>)>,
    /// For each import, as numbers in `files`. `None` lets the loader take what it finds first.
    of: Vec<Option<(usize, usize)>>,
}

impl<'a> Versions<'a> {
    /// `#[link_name = "name@VERSION"]` asks for a certain version, as with any linker, and `name@` is one that need not
    /// be there. Both lose what is behind the name. The imports `weak` need not be there either.
    fn new(os: &Os, names: &mut [&'a str], weak: &[usize]) -> Versions<'a> {
        let mut known: Vec<Option<(&str, &str)>> = names
            .iter_mut()
            .map(|n| match n.split_once('@') {
                None => version(os.libs, n),
                Some((name, "")) => {
                    *n = name;
                    None
                }
                Some((name, v)) => {
                    *n = name;
                    let file = version(os.libs, name).map_or(os.libc, |x| x.0);
                    Some((file, v.trim_start_matches('@')))
                }
            })
            .collect();
        // If a library lacks a version that is asked for, the program does not start. So nothing is said of these.
        for &i in weak {
            known[i] = None;
        }

        // In the order of the imports, but libc comes last, as linkers have it.
        let mut files: Vec<(&str, Vec<&str>)> = vec![];
        for libc in [false, true] {
            for (file, _) in known.iter().flatten() {
                if (*file == os.libc) == libc && files.iter().all(|x| x.0 != *file) {
                    files.push((file, vec![]));
                }
            }
        }
        let of = known
            .iter()
            .map(|k| {
                let (file, v) = (*k)?;
                let i = files.iter().position(|x| x.0 == file).unwrap();
                Some((i, number_in(&mut files[i].1, v)))
            })
            .collect();
        Versions { files, of }
    }

    /// `.gnu.version`, the number of a version for each symbol, and `.gnu.version_r`, which says for each file what
    /// they mean. `put` puts a name into the table of strings.
    fn tables(&self, dynamic: &mut Vec<[u64; 2]>, put: &mut dyn FnMut(&str) -> usize) -> (Vec<u8>, Vec<u8>) {
        // 0 is that of a symbol nobody else sees, 1 that of one without a version.
        let first: Vec<usize> = self
            .files
            .iter()
            .scan(2, |next, (_, versions)| {
                let first = *next;
                *next += versions.len();
                Some(first)
            })
            .collect();
        let mut numbers: Vec<u8> = vec![0, 0];
        for v in &self.of {
            numbers.extend((v.map_or(1, |(file, i)| first[file] + i) as u16).to_le_bytes());
        }

        // Both kinds of entries have 16 bytes, and end with the distance to the next one of their kind, or 0.
        let mut needs = vec![];
        for (i, (file, versions)) in self.files.iter().enumerate() {
            let is_last = i + 1 == self.files.len();
            let name = put(file);
            dynamic.push([dt::NEEDED, name as u64]);
            needs.extend(1u16.to_le_bytes());
            needs.extend((versions.len() as u16).to_le_bytes());
            for x in [name, 16, if is_last { 0 } else { 16 + versions.len() * 16 }] {
                needs.extend((x as u32).to_le_bytes());
            }
            for (j, v) in versions.iter().enumerate() {
                needs.extend(hash(v).to_le_bytes());
                needs.extend([0, 0]);
                needs.extend(((first[i] + j) as u16).to_le_bytes());
                for x in [put(v), if j + 1 < versions.len() { 16 } else { 0 }] {
                    needs.extend((x as u32).to_le_bytes());
                }
            }
        }
        (numbers, needs)
    }
}

/// Leaves only those of the libraries of `BSD` that the program imports something from.
fn libraries_for_freebsd(os: &Os, names: &[&str], libs: &mut Vec<String>) {
    let without_version = names.iter().filter(|n| !n.contains('@') && version(os.libs, n).is_none());
    let more: Vec<&str> = without_version.filter_map(|n| more_of_freebsd(n)).collect();
    libs.retain(|l| BSD.iter().all(|x| x.1 != l) || more.contains(&&l[..]));

    // libc has `pthread_key_create` too, but there it always fails: it needs the library for threads.
    let threads = "libthr.so.3";
    let has_threads = |n: &&str| version(os.libs, n).is_some_and(|x| x.0 == threads);
    if more.contains(&threads) || names.contains(&"pthread_key_create") && !names.iter().any(has_threads) {
        libs.push(threads.into());
    }
}

/// push rbp; mov rbp, rsp; and rsp, -16; call `to`: goes on elsewhere, with a frame that the unwinder can walk.
fn begin_unwinding(asm: &mut Asm, to: usize) {
    asm.op(&[0x55, 0x48, 0x89, 0xe5]);
    asm.op(&[0x48, 0x83, 0xe4, 0xf0]);
    asm.op_to(&[0xe8], to);
}

/// What `report_code` refers to.
struct Report {
    rt_report: usize,
    table: usize,
    state: usize,
    /// For a panic: the fn that takes the message, and the one that goes on with it.
    message: usize,
    start: usize,
    /// For `panic::locate`: the pointers to these imports.
    write: usize,
    abort: usize,
}

/// The code that a failing check calls, or `panic::locate` if `locates`. It calls `rt_report(registers, return address,
/// rsp, table, write, state)`, whose last argument has 1 for `locate` and 2 for a panic besides the address.
fn report_code(at: usize, locates: bool, r: &Report) -> Asm {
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

/// Calls `main` and gives what it returns. A panic that it lets out goes to `caught`, and 101 is given.
fn around_main(at: usize, main: usize, caught: usize) -> Asm {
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
fn attempt(at: usize) -> Asm {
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
unsafe fn no_pointer(field: *mut u8) {
    let op = field.sub(2);
    if *op == 0xff && *op.add(1) == 0x15 {
        *op = 0x67;
        *op.add(1) = 0xe8;
    } else if *op == 0x8b && *op.add(1) & 0xc7 == 5 {
        *op = 0x8d;
    }
}

/// For an address that is a number `lea r, [rip + n]` becomes `mov r, n`. `field`: where n is.
unsafe fn load_number(field: *mut u8) {
    let op = field.sub(3);
    let register = *op.add(2) >> 3 & 7;
    (*op, *op.add(1), *op.add(2)) = (0x48 | *op >> 2 & 1, 0xc7, 0xc0 | register);
}

/// The entry point on FreeBSD. It does what `crt1.o` does there; libraries since 14.0 have `__libc_start1` for this,
/// but programs for older ones have to do it themselves. rdi: argc, argv, envp; rsi: what the loader wants to have
/// called at the end. `atexit` and `exit`: the pointers to these.
fn start_on_freebsd(at: usize, main: usize, atexit: usize, exit: usize) -> Asm {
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
fn start_on_linux(at: usize, main: usize, start_main: usize) -> Asm {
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

/// `.dynsym` and `.dynstr`, by their numbers in `SECTIONS`, where other sections refer to them.
const DYNSYM: u32 = 8;
const DYNSTR: u32 = 9;

/// The names of the sections, each with a 0 behind it. Every part that is loaded has a section: `strip` leaves out what
/// has none.
const SECTIONS: &[u8] = b"\0.text\0.rodata\0.got\0.dynamic\0.data\0.bss\0.interp\0.dynsym\0.dynstr\
    \0.rela.dyn\0.gnu.version_r\0.gnu.version\0.note.tag\0.hash\0.eh_frame_hdr\0.eh_frame\
    \0.gcc_except_table\0.tdata\0.tbss\0.symtab\0.strtab\0.shstrtab\0";
const DEBUG: &[u8] = b".debug_abbrev\0.debug_info\0.debug_line\0.debug_str\0";

/// Where the code is that is made here. It comes behind that of the program.
struct Routines {
    /// A jump for each import: what code calls, and what has the address of the fn.
    stubs: usize,
    /// What checks call that fail, then what `panic::locate` calls and the table for both, if anything panics.
    report: usize,
    start: usize,
    /// For each of `PARTS` that the program has.
    parts: usize,
    /// `around_main`, and `attempt` at `TRY`.
    wrappers: usize,
    end: usize,
}

impl Routines {
    /// `report`: the size of what that needs. The first ones are at 0, see `moved`.
    fn new(imports: usize, report: usize, parts: usize, has_wrappers: bool) -> Routines {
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

    fn moved(self, by: usize) -> Routines {
        Routines {
            stubs: self.stubs + by,
            report: self.report + by,
            start: self.start + by,
            parts: self.parts + by,
            wrappers: self.wrappers + by,
            end: self.end + by,
        }
    }
}

/// Makes the program and gives its bytes. First it is found out what the program needs from elsewhere, for the number
/// of imports decides where everything is. Then the tables are made that say where things are, and at last all is
/// written into the image, the code by several threads.
pub fn link<C: Gen>(g: &G, cgs: &[C], fnpos: &VArr<FnPlace, FnId>, mut o: Order, threads: usize) -> (*mut u8, usize) {
    // Position-independent, like what rustc makes. The code always is; only pointers in data need the loader.
    let code_objects = std::mem::take(&mut o.code_objects);
    let is_freebsd = g.target.os == "freebsd";
    let os = if is_freebsd { &FREEBSD } else { &LINUX };

    // ---- What the program imports. From here on an import is its number in `names`; the list only grows.

    let mut externs = externs(g, &o, false);
    drop_dead_imports(g, cgs, &o, fnpos, &code_objects, &mut externs);
    let (mut names, exit) = imports(g, &externs);
    let end_program = end_import(g, &mut names, exit);
    let strong = names.len();
    let statics = extern_statics(g, cgs, &o, &mut names);
    let mut weak = weak_imports(g, &statics, strong);

    let mut native = native_libs(g, &soname);
    let (tries, core_panics, unwinds) = (o.tries, o.core_panics, o.unwinds);
    let has_frames = o.unwinds || o.walks;
    let copied = thread_statics(g, &o);
    let mut c_objects = Objects::load(
        g,
        &native.archives,
        std::mem::take(&mut o.c_files),
        &mut names,
        largest_align(g, &copied),
        &|n| version(os.libs, n).is_some(),
    );

    let vars: Vec<usize> = os.vars.iter().map(|n| number_in(&mut names, n)).collect();
    let start_import = number_in(&mut names, os.start);
    let mut panics = Panics::new(g, cgs, &o, &mut names);

    // The import that stands for the fn, the one that it jumps to, what comes before the jump.
    let mut parts: Vec<(usize, usize, &[u8])> = vec![];
    for i in 0..names.len() {
        if let Some(p) = os.parts.iter().find(|p| p.0 == names[i]) {
            parts.push((i, number_in(&mut names, p.1), p.2));
        }
    }

    // Where the unwinder is, for a program that names it itself. Else it is opened when something panics.
    if names.iter().any(|n| n.starts_with("_Unwind_")) && !native.dynamic.iter().any(|l| l == "libgcc_s.so.1") {
        native.dynamic.push("libgcc_s.so.1".into());
    }
    if is_freebsd {
        libraries_for_freebsd(os, &names, &mut native.dynamic);
    }
    weak.extend((0..names.len()).filter(|i| names[*i].ends_with('@')));
    let versions = Versions::new(os, &mut names, &weak);
    // A name without a version that nobody else has, either.
    let is_there = |n: &str| {
        os.vars.contains(&n) || os.parts.iter().any(|p| p.0 == n) || is_freebsd && more_of_freebsd(n).is_some()
    };
    let is_open = |i: &usize| {
        versions.of[*i].is_none() && !weak.contains(i) && !c_objects.local.contains_key(i) && !is_there(names[*i])
    };
    let open: Vec<&str> = (0..names.len()).filter(is_open).map(|i| names[i]).collect();
    if !open.is_empty() {
        let whole = undefined::Code { cgs, order: &o, places: fnpos };
        undefined::check(g, &whole, open, &mut native);
    }
    let libs = native.dynamic;
    let imports = names.len();

    // ---- Where everything is.

    let runpath = g.orders.link.rpath.join(":");
    // The number of entries has to be known before they are made: 12 are always there.
    let dynamic_count = 12
        + !runpath.is_empty() as usize
        + versions.files.len()
        + is_freebsd as usize
        + libs.len()
        + 2 * c_objects.calls[..3].iter().filter(|x| x.1 != 0).count();
    let report_size = panics.as_ref().map_or(0, |p| p.size(REPORT_CODE));
    let routines = Routines::new(imports, report_size, parts.len(), tries || core_panics);

    // What the data begins with, for now counted from there.
    let dynamic_at = imports * 8;
    let vars_at = dynamic_at + dynamic_count * 16;
    let state_at = vars_at + vars.len() * 8;
    let pointers_end = state_at + panics.is_some() as usize * 8;

    let room_for_c = if c_objects.text == 0 {
        0
    } else {
        c_objects.align + c_objects.text
    };
    let mut p = place(
        g,
        o,
        &code_objects,
        fnpos,
        Shape {
            header: crate::macho::HEADER_ROOM,
            stub: STUB,
            extra: routines.end + room_for_c,
            data_head: align_up(pointers_end, c_objects.align) + c_objects.data,
            page: PAGE,
            descriptor: 0,
            thread_statics: copied,
            thread_of_c: (c_objects.calls[3].1, c_objects.tls),
        },
    );
    if c_objects.align > PAGE {
        fail(0, "unsupported: section of a C library with an alignment of more than a page");
    }
    if p.memory_end > 2 << 30 {
        fail(0, "program too large");
    }
    let routines = routines.moved(p.extra);
    c_objects.tb = align_up(routines.end, c_objects.align);
    c_objects.db = p.data + align_up(pointers_end, c_objects.align);

    // The pointers to the imports, which the loader fills in before the program starts.
    let pointers = p.data;
    let pointer_to = |import: usize| pointers + import * 8;
    let (dynamic_at, vars_at, state_at) = (pointers + dynamic_at, pointers + vars_at, pointers + state_at);
    for &(object, import) in &statics {
        p.object_at[object] = pointer_to(import) as u64;
    }

    let (batches, bases) = (&p.batches[..], &p.bases[..]);
    let addresses = CodeAddresses {
        g,
        batches,
        bases,
        batch_of: &p.batch_of,
        fnpos,
        stubs: routines.stubs,
        stub: STUB,
    };
    let code = |t: CodeRef| addresses.of(t);
    let unwinding = |i: usize| code(CodeRef::of_instance(g.unwind_fns[i].load(Relaxed)));
    let main = if unwinds {
        routines.wrappers
    } else {
        code(CodeRef::of_fn(g.main.peek().unwrap()))
    };
    crate::subt("place");

    // ---- Tables for the loader, in the file after the data and mapped on their own.

    let mut strings = vec![0u8];
    let mut put_string = |s: &str| {
        let at = strings.len();
        strings.extend(s.as_bytes());
        strings.push(0);
        at
    };

    let mut symbols_table = vec![0u8; SYMBOL];
    for (i, name) in names.iter().enumerate() {
        symbols_table.extend((put_string(name) as u32).to_le_bytes());
        // How it is seen and what it is, a 0, the number of its section, address, size.
        if let Some(k) = vars.iter().position(|v| *v == i) {
            // A global variable of ours. That it has a section is all that matters, not which one.
            symbols_table.extend([0x11, 0, 1, 0]);
            symbols_table.extend((vars_at as u64 + k as u64 * 8).to_le_bytes());
            symbols_table.extend(8u64.to_le_bytes());
        } else {
            // A fn, weak or global, from elsewhere.
            symbols_table.extend([if weak.contains(&i) { 0x22 } else { 0x12 }, 0, 0, 0]);
            symbols_table.extend([0; 16]);
        }
    }

    let mut dynamic: Vec<[u64; 2]> = vec![];
    for l in &libs {
        dynamic.push([dt::NEEDED, put_string(l) as u64]);
    }
    if !runpath.is_empty() {
        dynamic.push([dt::RUNPATH, put_string(&runpath) as u64]);
    }
    let lists = [
        (dt::INIT_ARRAY, dt::INIT_ARRAYSZ),
        (dt::FINI_ARRAY, dt::FINI_ARRAYSZ),
        (dt::PREINIT_ARRAY, dt::PREINIT_ARRAYSZ),
    ];
    for (&(at, size), (list, list_size)) in c_objects.calls.iter().zip(lists) {
        if size != 0 {
            dynamic.push([list, (c_objects.db + at) as u64]);
            dynamic.push([list_size, size as u64]);
        }
    }
    let (mut symbol_versions, needs) = versions.tables(&mut dynamic, &mut put_string);

    // ---- The pointers that the loader fills in.

    let mut relocations: Vec<Relocation> = vec![];
    let ours = |f: LinkedBits| own_address(g, f, fnpos, &code, &p.object_at);
    let address_of = |x: &Spot| match x {
        Spot::Sec(s, o) => c_objects.at(*s, *o) as u64,
        Spot::Own(f) => ours(*f) as u64,
        Spot::Zero => 0,
    };
    // A pointer at `at` to an import, which may be something in a C library that is in the program.
    let bind = |at: u64, import: usize, add: u64| match c_objects.local.get(&import) {
        Some(Spot::Zero) => [at, R_NONE, 0],
        Some(x) => [at, R_RELATIVE, address_of(x) + add],
        None => [at, symbol(import) | R_64, add],
    };
    for i in 0..imports {
        let at = pointer_to(i) as u64;
        relocations.push(match parts.iter().position(|p| p.0 == i) {
            Some(k) => [at, R_RELATIVE, (routines.parts + k * PART) as u64],
            None if c_objects.local.contains_key(&i) => bind(at, i, 0),
            None => [at, symbol(i) | R_GLOB_DAT, 0],
        });
    }
    for r in c_objects.rels.iter().filter(|r| r.kind == K::Abs) {
        let at = c_objects.at(r.sec, r.at as i64) as u64;
        relocations.push(match &r.to {
            To::Import(i) => bind(at, *i, r.add as u64),
            To::At(Spot::Zero) => [at, R_NONE, 0],
            To::At(x) => [at, R_RELATIVE, (address_of(x) as i64 + r.add) as u64],
        });
    }

    // Those in the data of the program. What some point to is a number that does not move: it needs no loader and is
    // written at the end.
    let mut own_pointers: Vec<(usize, u64)> = vec![];
    let mut numbers: Vec<(usize, u64)> = vec![];
    for &i in p.objects.iter().filter(|i| p.object_at[**i] != 0) {
        let from = p.thread.bytes(i, p.object_at[i]);
        for &(offset, to, add) in &g.ob(i).relocs {
            let (at, add) = (from + offset as usize, add as i32 as i64);
            if let Some(x) = statics.iter().find(|x| x.0 == to as usize) {
                relocations.push(bind(at as u64, x.1, add as u64));
                continue;
            }
            let to = p.object_at[to as usize];
            match number(to) {
                None => own_pointers.push((at, to.wrapping_add_signed(add))),
                Some(n) => numbers.push((at, n.wrapping_add_signed(add))),
            }
        }
    }
    own_pointers.sort_unstable();
    own_pointers.dedup();
    relocations.extend(own_pointers.iter().map(|x| [x.0 as u64, R_RELATIVE, x.1]));

    // ---- Where the tables are, counted from the first, the name of the loader, which has less than 32 bytes.

    let (tables_offset, tables_address) = (p.file_end, p.memory_end);
    let symbols_at = 32;
    let strings_at = symbols_at + symbols_table.len();
    let relocations_at = align_up(strings_at + strings.len(), 8);
    let needs_at = relocations_at + relocations.len() * 24;
    let versions_at = needs_at + needs.len();
    let versions_size = symbol_versions.len();

    // FreeBSD's loader wants a hash table to know the number of symbols, and to find ours: one list, of these alone.
    let note_at = align_up(versions_at + versions_size, 4);
    if is_freebsd {
        symbol_versions.resize(note_at - versions_at, 0);
        // The number of lists and of symbols, the first of the list, then for each symbol the next one.
        let mut hash = vec![0u32; imports + 4];
        (hash[0], hash[1]) = (1, imports as u32 + 1);
        for &v in &vars {
            hash[v + 4] = hash[2];
            hash[2] = v as u32 + 1;
        }
        symbol_versions.extend(NOTE.iter().chain(&hash).flat_map(|x| x.to_le_bytes()));
        dynamic.push([dt::HASH, (tables_address + note_at + size_of_val(&NOTE)) as u64]);
    }

    // The frames of the code that is made here, as `Emit::word` has them, for the unwinder. The panic routine, where it
    // goes on with `__unwind_start`, has that of `push rbp; mov rbp, rsp`.
    let catch = |pad: usize| {
        if is_freebsd {
            vec![kind::BSD, kind::TRY, pad as u8]
        } else {
            vec![kind::TRY, pad as u8]
        }
    };
    let frames = [
        (routines.stubs, 0, vec![]),
        (routines.report, 0x42, vec![]),
        (routines.start, NONE, vec![]),
        (routines.wrappers, 1 << 7, catch(MAIN_PAD)),
        (routines.wrappers + TRY, 1 << 7 | 5, catch(TRY_PAD)),
        (routines.wrappers + TRY + TRY_SIZE, 0, vec![]),
        (routines.end, NONE, vec![]),
    ]
    .map(|x| (x.0 as u32, x.1, x.2));
    let mut tables_size = versions_at + symbol_versions.len();
    let mut frame_header = 0..0;
    let mut frame_tables = None;
    if has_frames {
        symbol_versions.resize(align_up(tables_size, 4) - versions_at, 0);
        let at = versions_at + symbol_versions.len();
        let t = Eh::new(cgs, batches, bases, &frames, routines.end as u32, !unwinds, threads);
        frame_header = at..at + t.sizes().0;
        tables_size = at + t.sizes().1;
        frame_tables = Some((t, at));
    }
    crate::subt("tables");

    // ---- Behind what is loaded: the names of the fns, the table of them, and the sections that say where both are.

    let symbols = g.symbols.then(|| {
        let made_here = [
            (routines.stubs, "stubs"),
            (routines.report, "panicked"),
            (routines.start, "_start"),
            (routines.wrappers, "start"),
            (routines.wrappers + TRY, "__rust_try"),
            (routines.end, ""),
        ];
        crate::symbols::symbols(g, batches, bases, &p.batch_of, fnpos, &made_here, threads)
    });
    crate::subt(" symbols");
    let lines = symbols
        .as_ref()
        .filter(|_| g.debug)
        .map(|s| crate::lines::tables(g, cgs, batches, bases, s, 0, true, threads));
    crate::subt(" lines");

    let thread = &p.thread;
    let has_thread = thread.size != 0;
    // Those of what is loaded, with the empty one at the start. Then three more, and with `-g` four for the lines.
    let loaded_sections = 13 + is_freebsd as usize * 2 + if has_frames { 3 } else { 0 } + has_thread as usize * 3;
    let section_count = loaded_sections + 3 + if lines.is_some() { 4 } else { 0 };
    let section_names = [SECTIONS, if lines.is_some() { DEBUG } else { &[] }].concat();
    let loaded_end = tables_offset + tables_size;
    let fn_symbols_at = align_up(loaded_end, 8);
    let total = symbols.as_ref().map_or(loaded_end, |s| {
        let lines_size = lines.as_ref().map_or(0, |l| l.size());
        let names_at = fn_symbols_at + SYMBOL + s.n * SYMBOL;
        align_up(names_at + s.text + section_names.len() + lines_size, 8) + section_count * SECTION_HEADER
    });
    let section_headers_at = if symbols.is_some() {
        total - section_count * SECTION_HEADER
    } else {
        0
    };

    // ---- From here on all is written.

    let site = Site::new(cgs, batches, bases, total, threads);
    let img = Img(site.img.0);
    crate::subt(" room");
    let put = |at: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(at), b.len()) };
    let put_words = |at: usize, words: &[u64]| {
        for (i, x) in words.iter().enumerate() {
            put(at + i * 8, &x.to_le_bytes());
        }
    };
    let put_code = |asm: Asm| put(asm.at, &asm.bytes);

    // Program headers.
    use pt::{R, W, X};
    let count = 7 + is_freebsd as usize + has_frames as usize + has_thread as usize;
    let headers_size = PROGRAM_HEADER * count;
    let interp = os.interp.len();
    let data_size = p.data_end - p.data;
    let stack = g.orders.link.stack.unwrap_or(0) as usize;
    let mut segments = vec![
        ProgramHeader::new(pt::PHDR, R, HEADER, HEADER, headers_size, 8),
        ProgramHeader::new(pt::INTERP, R, tables_offset, tables_address, interp, 1),
        ProgramHeader::new(pt::LOAD, R | X, 0, 0, p.constants_end, PAGE),
        ProgramHeader {
            size: p.memory_end - p.data,
            ..ProgramHeader::new(pt::LOAD, R | W, p.data, p.data, data_size, PAGE.max(p.align))
        },
        ProgramHeader::new(pt::LOAD, R, tables_offset, tables_address, tables_size, PAGE),
        ProgramHeader::new(pt::DYNAMIC, R | W, dynamic_at, dynamic_at, dynamic_count * 16, 8),
        // Without X: what is on the stack cannot be run.
        ProgramHeader { size: stack, ..ProgramHeader::new(pt::GNU_STACK, R | W, 0, 0, 0, 16) },
    ];
    if has_thread {
        segments.push(ProgramHeader {
            size: thread.size,
            ..ProgramHeader::new(pt::TLS, R, thread.at, thread.at, thread.file, thread.align)
        });
    }
    let table = |kind, at: usize, size| ProgramHeader::new(kind, R, tables_offset + at, tables_address + at, size, 4);
    if is_freebsd {
        segments.push(table(pt::NOTE, note_at, size_of_val(&NOTE)));
    }
    if has_frames {
        segments.push(table(pt::GNU_EH_FRAME, frame_header.start, frame_header.len()));
    }
    debug_assert_eq!(segments.len(), count);

    // 64 bits, little-endian, version 1, then the system: 9 is FreeBSD.
    let mut header: Vec<u8> = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
    if is_freebsd {
        header[7] = 9;
    }
    header.extend(ET_DYN.to_le_bytes());
    header.extend(EM_X86_64.to_le_bytes());
    header.extend(1u32.to_le_bytes());
    for x in [routines.start, HEADER, section_headers_at] {
        header.extend((x as u64).to_le_bytes());
    }
    header.extend(0u32.to_le_bytes());
    // The sizes of this header and of the others with their numbers, and which section has the names of the sections.
    let (sections, names_section) = if symbols.is_some() {
        (section_count, loaded_sections + 2)
    } else {
        (0, 0)
    };
    for x in [HEADER, PROGRAM_HEADER, count, SECTION_HEADER, sections, names_section] {
        header.extend((x as u16).to_le_bytes());
    }
    for s in &segments {
        s.write(&mut header);
    }
    put(0, &header);

    // The code that is made here.
    for i in 0..imports {
        let mut stub = Asm::new(routines.stubs + i * STUB);
        stub.op_to(&[0xff, 0x25], pointer_to(i)); // jmp [pointer]
        put_code(stub);
    }
    for (k, &(_, to, before)) in parts.iter().enumerate() {
        let mut part = Asm::new(routines.parts + k * PART);
        part.op(before);
        part.op_to(&[0xff, 0x25], pointer_to(to)); // jmp [pointer]
        put_code(part);
    }
    if let Some(q) = &mut panics {
        let table = routines.report + REPORT_CODE;
        q.table.place(bases, table);
        put(table, &q.table.b);
        let report = Report {
            rt_report: code(q.report),
            table,
            state: state_at,
            message: unwinding(part::MESSAGE),
            start: unwinding(part::START),
            write: pointer_to(q.write),
            abort: pointer_to(q.abort),
        };
        put_code(report_code(routines.report, false, &report));
        put_code(report_code(routines.report + REPORT_CODE / 2, true, &report));
    } else {
        let mut asm = Asm::new(routines.report);
        if core_panics {
            begin_unwinding(&mut asm, unwinding(part::START));
        } else {
            // The stack may be misaligned: the trap can be in a fn that calls nothing.
            asm.op(&[0x48, 0x83, 0xe4, 0xf0]); // and rsp, -16
            asm.op(&[0xbf, 101, 0, 0, 0]); // mov edi, 101
            asm.op_to(&[0xff, 0x15], pointer_to(end_program)); // call [exit] or [abort]
        }
        put_code(asm);
    }
    if unwinds {
        put_code(around_main(routines.wrappers, code(CodeRef::of_fn(g.main.peek().unwrap())), unwinding(part::MAIN)));
    }
    if tries {
        put_code(attempt(routines.wrappers + TRY));
    }
    put_code(if is_freebsd {
        start_on_freebsd(routines.start, main, pointer_to(start_import), pointer_to(exit))
    } else {
        start_on_linux(routines.start, main, pointer_to(start_import))
    });

    // C libraries and data.
    (c_objects.calls[3].1, c_objects.tls) = (thread.size, thread.align);
    let stub_of = |i: usize| (routines.stubs + i * STUB) as i64;
    c_objects.put(img.0, &ours, &stub_of, &|i| pointer_to(i) as i64);
    for &i in &p.objects {
        // Large zeros are behind the end of the file.
        if p.object_at[i] != 0 && p.object_at[i] < p.file_end as u64 {
            put(p.object_at[i] as usize, &g.ob(i).bytes);
        }
    }
    for &(i, at) in thread.objects.iter().filter(|x| x.1 < thread.at + thread.file) {
        put(at, &g.ob(i).bytes);
    }
    for (at, n) in &numbers {
        put(*at, &n.to_le_bytes());
    }
    crate::subt(" objects");

    // Tables for the loader, and at last `.dynamic`, which says where they are.
    let table = |at: usize| (tables_address + at) as u64;
    dynamic.extend([
        [dt::STRTAB, table(strings_at)],
        [dt::SYMTAB, table(symbols_at)],
        [dt::STRSZ, strings.len() as u64],
        [dt::SYMENT, SYMBOL as u64],
        [dt::RELA, table(relocations_at)],
        [dt::RELASZ, relocations.len() as u64 * 24],
        [dt::RELAENT, 24],
        [dt::FLAGS_1, dt::PIE],
        [dt::VERSYM, table(versions_at)],
        [dt::VERNEED, table(needs_at)],
        [dt::VERNEEDNUM, versions.files.len() as u64],
        [dt::NULL, 0],
    ]);
    debug_assert_eq!(dynamic.len(), dynamic_count);
    put_words(dynamic_at, dynamic.as_flattened());
    put(tables_offset, os.interp);
    put(tables_offset + symbols_at, &symbols_table);
    put(tables_offset + strings_at, &strings);
    put_words(tables_offset + relocations_at, relocations.as_flattened());
    put(tables_offset + needs_at, &needs);
    put(tables_offset + versions_at, &symbol_versions);
    if let Some((t, at)) = &frame_tables {
        let personality = if unwinds { unwinding(part::PERSONALITY) } else { 0 };
        t.write(unsafe { img.0.add(tables_offset + at) }, tables_address + at, personality, &code, threads);
    }
    crate::subt(" unwind");

    if let Some(s) = &symbols {
        // The table begins with an empty entry.
        let names_at = fn_symbols_at + SYMBOL + s.n * SYMBOL;
        put(fn_symbols_at, &[0; SYMBOL]);
        s.write(&img, fn_symbols_at + SYMBOL, names_at, threads, |x, name| {
            // A local fn in section 1, `.text`: the name, 2 for a fn, the section, address, size.
            let mut e = [0u8; SYMBOL];
            e[..4].copy_from_slice(&name.to_le_bytes());
            (e[4], e[6]) = (2, 1);
            e[8..16].copy_from_slice(&(x.at as u64).to_le_bytes());
            e[16..].copy_from_slice(&((x.end - x.at) as u64).to_le_bytes());
            e
        });
        crate::subt(" symbols copied");
        let section_names_at = names_at + s.text;
        put(section_names_at, &section_names);

        let name = |n: &str| {
            let n = n.as_bytes();
            let is_it = |x: &[u8]| x[..n.len()] == *n && x[n.len()] == 0;
            section_names.windows(n.len() + 1).position(is_it).unwrap() as u32
        };
        // In the first two parts of the file an offset is an address, too.
        let same = |n: &str, kind: u32, flags: u64, from: usize, to: usize, align: usize| SectionHeader {
            name: name(n),
            kind,
            flags,
            address: from,
            offset: from,
            size: to - from,
            align,
            ..Default::default()
        };
        // What the loader and the unwinder read.
        let table = |n: &str, kind: u32, from: usize, to: usize, align: usize| SectionHeader {
            address: tables_address + from,
            offset: tables_offset + from,
            ..same(n, kind, sh::ALLOC, from, to, align)
        };
        let not_loaded = |n: &str, kind: u32, offset: usize, size: usize, align: usize| SectionHeader {
            name: name(n),
            kind,
            offset,
            size,
            align,
            ..Default::default()
        };

        let data = sh::ALLOC | sh::WRITE;
        let data_end = if has_thread { thread.at } else { p.data_end };
        // This order is that of `SECTIONS`, and their numbers are `DYNSYM` and `DYNSTR`.
        let mut sections = vec![
            SectionHeader::default(),
            same(".text", sh::PROGBITS, sh::ALLOC | sh::EXEC, crate::macho::HEADER_ROOM, p.constants, 16),
            same(".rodata", sh::PROGBITS, sh::ALLOC, p.constants, p.constants_end, 1),
            SectionHeader { entry_size: 8, ..same(".got", sh::PROGBITS, data, pointers, dynamic_at, 8) },
            SectionHeader {
                link: DYNSTR,
                entry_size: 16,
                ..same(".dynamic", sh::DYNAMIC, data, dynamic_at, vars_at, 8)
            },
            same(".data", sh::PROGBITS, data, vars_at, data_end, 1),
            same(".bss", sh::NOBITS, data, p.data_end, p.memory_end, 1),
            table(".interp", sh::PROGBITS, 0, os.interp.len(), 1),
            // `info`: the first symbol that is not local.
            SectionHeader {
                link: DYNSTR,
                info: 1,
                entry_size: SYMBOL,
                ..table(".dynsym", sh::DYNSYM, symbols_at, strings_at, 8)
            },
            table(".dynstr", sh::STRTAB, strings_at, strings_at + strings.len(), 1),
            SectionHeader {
                link: DYNSYM,
                entry_size: 24,
                ..table(".rela.dyn", sh::RELA, relocations_at, needs_at, 8)
            },
            SectionHeader {
                link: DYNSTR,
                info: versions.files.len() as u32,
                ..table(".gnu.version_r", sh::GNU_VERNEED, needs_at, versions_at, 1)
            },
            SectionHeader {
                link: DYNSYM,
                entry_size: 2,
                ..table(".gnu.version", sh::GNU_VERSYM, versions_at, versions_at + versions_size, 2)
            },
        ];
        if is_freebsd {
            let hash_at = note_at + size_of_val(&NOTE);
            sections.push(table(".note.tag", sh::NOTE, note_at, hash_at, 4));
            sections.push(SectionHeader {
                link: DYNSYM,
                entry_size: 4,
                ..table(".hash", sh::HASH, hash_at, versions_at + symbol_versions.len(), 4)
            });
        }
        if let Some((t, at)) = &frame_tables {
            let (header, size) = t.sizes();
            let rows_at = at + size - t.rows();
            sections.push(table(".eh_frame_hdr", sh::PROGBITS, *at, at + header, 4));
            sections.push(table(".eh_frame", sh::PROGBITS, at + header, rows_at, 4));
            sections.push(table(".gcc_except_table", sh::PROGBITS, rows_at, at + size, 1));
        }
        if has_thread {
            // The zeros of `.tbss` have an address, but no place there: what comes next has the same one.
            let end = thread.at + thread.file;
            let flags = data | sh::THREAD;
            sections.push(same(".tdata", sh::PROGBITS, flags, thread.at, end, thread.align));
            sections.push(SectionHeader {
                size: thread.size - thread.file,
                ..same(".tbss", sh::NOBITS, flags, end, end, thread.align)
            });
            sections.push(same(".data", sh::PROGBITS, data, end, p.data_end, 1));
        }
        debug_assert_eq!(sections.len(), loaded_sections);
        sections.push(SectionHeader {
            link: loaded_sections as u32 + 1,
            info: s.n as u32 + 1,
            entry_size: SYMBOL,
            ..not_loaded(".symtab", sh::SYMTAB, fn_symbols_at, SYMBOL + s.n * SYMBOL, 8)
        });
        sections.push(not_loaded(".strtab", sh::STRTAB, names_at, s.text, 1));
        sections.push(not_loaded(".shstrtab", sh::STRTAB, section_names_at, section_names.len(), 1));
        if let Some(l) = &lines {
            // The names of fns are there once, for both tables. The flags are those that others have here.
            sections.push(SectionHeader {
                flags: sh::MERGE | sh::STRINGS,
                entry_size: 1,
                ..not_loaded(".debug_str", sh::PROGBITS, names_at, s.text, 1)
            });
            let mut from = section_names_at + section_names.len();
            l.write(&img, from, threads);
            for (n, size) in crate::lines::SECTIONS.iter().zip(l.sizes()) {
                sections.push(not_loaded(&format!(".{n}"), sh::PROGBITS, from, size, 1));
                from += size;
            }
        }
        debug_assert_eq!(sections.len(), section_count);
        for (i, x) in sections.iter().enumerate() {
            put_words(section_headers_at + i * SECTION_HEADER, &x.words());
        }
    }
    crate::subt(" lines copied");
    drop((lines, symbols, frame_tables));
    crate::subt("data");

    // ---- The code: each batch is copied to its place, then what it refers to is filled in.

    each_batch(threads, bases, |i| {
        let b = &batches[i];
        let begin = site.copy(cgs, b, i, bases[i]);
        for r in b.relocs(cgs) {
            let offset = (r.at - b.start) as usize;
            // SAFETY: the offset is within the batch, for which there is room in the image, and only this thread
            // writes it.
            let field = unsafe { begin.add(offset) };
            let to = match r.refers_to() {
                RelocTarget::Code(x) => {
                    let f = x.as_fn().filter(|f| !g.fns[*f].has_body());
                    // Not 0 only for a place within the code of a `global_asm!`, see `asm::far_entry`.
                    // SAFETY: as for `field`.
                    let within = unsafe { (field as *const u32).read_unaligned() } as usize;
                    within
                        + match f {
                            // Calls of imports go through the pointer at once, not through the stub.
                            Some(f) if g.meant(f).is_none() => pointer_to(g.number_of(f)),
                            // It was only declared when this code of an image was made, and is in the program after
                            // all.
                            Some(f) if f < g.base.fns || g.win.no != 0 && g.fns[f].cabi => {
                                // SAFETY: such a reference has an instruction in front.
                                unsafe { no_pointer(field) };
                                code(x)
                            }
                            _ => code(x),
                        }
                }
                RelocTarget::Address(x) => code(x),
                RelocTarget::Object(x) => match number(p.object_at[x]) {
                    None => p.object_at[x] as usize,
                    Some(n) => {
                        // One in the copies of a thread is already asked for as a number.
                        if n & THREAD == 0 {
                            // SAFETY: the address of an object is taken by a `lea`.
                            unsafe { load_number(field) };
                        }
                        // SAFETY: as for `field`.
                        unsafe { (field as *mut i32).write_unaligned(n as i32) };
                        continue;
                    }
                },
                RelocTarget::Routine(ROUTINE_PANIC) => routines.report,
                RelocTarget::Routine(ROUTINE_LOCATE) => routines.report + REPORT_CODE / 2,
                RelocTarget::Routine(_) => routines.wrappers + TRY,
            };
            // The distance from the end of the instruction, which is that of the field.
            let distance = to as i32 - (bases[i] + offset + 4) as i32;
            // SAFETY: as for `field`.
            unsafe { (field as *mut i32).write_unaligned(distance) };
        }
    });
    (img.0, total)
}
