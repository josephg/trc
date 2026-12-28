//! What differs between the systems that have ELF, and what their libraries have.
use crate::glob::*;

/// A fn that is not in the libraries themselves: its name, the import that does it, and what comes before the jump
/// there.
pub(super) type Part = (&'static str, &'static str, &'static [u8]);

pub(super) struct Os {
    /// The loader, with a 0 behind it.
    pub interp: &'static [u8],
    pub libs: &'static NameList,
    pub libc: &'static str,
    pub parts: &'static [Part],
    /// What the entry point calls first. It is an import, as `exit` is.
    pub start: &'static str,
    /// Variables that a program has to define itself, for libc.
    pub vars: &'static [&'static str],
}

pub(super) static LINUX: Os = Os {
    interp: b"/lib64/ld-linux-x86-64.so.2\0",
    libs: &GLIBC,
    libc: "libc.so.6",
    parts: &PARTS,
    start: "__libc_start_main",
    vars: &[],
};

pub(super) static FREEBSD: Os = Os {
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
pub(super) fn more_of_freebsd(name: &str) -> Option<&'static str> {
    // For each library a line that begins with it.
    let mut lines = include_str!("../fbsd_more.txt").lines().filter_map(|l| l.split_once(' '));
    lines.find(|l| l.1.split(' ').any(|n| n == name)).map(|l| l.0)
}

/// What makes a file one of FreeBSD's for the kernel and the loader, as in `crt1.o`: for which release it was made
/// (`__FreeBSD_version`). It switches old behaviour on; 12.0 is the first without any that concerns a program. An
/// administrator can forbid files for a later release than the running one.
pub(super) const NOTE: [u32; 6] = [8, 4, 1, u32::from_le_bytes(*b"Free"), u32::from_le_bytes(*b"BSD\0"), 1200086];

/// What glibc 2.17 has, made by tools/glibc.py: files with versions on the first line, then each name with the place of
/// its own there, sorted. A reference has to say its version: without one it gets the oldest, which may be something
/// else (the old `pthread_cond_t` is smaller, the old `realpath` wants a buffer), or with a later glibc one that has
/// changed since.
static GLIBC: NameList = NameList { text: GLIBC_TEXT, lines: &lines::<{ GLIBC_N }>(GLIBC_TEXT) };
static FBSD: NameList = NameList { text: FBSD_TEXT, lines: &lines::<{ FBSD_N }>(FBSD_TEXT) };
const GLIBC_TEXT: &str = include_str!("../glibc.txt");
const GLIBC_N: usize = count(GLIBC_TEXT);
const FBSD_TEXT: &str = include_str!("../fbsd.txt");
const FBSD_N: usize = count(FBSD_TEXT);

pub(super) struct NameList {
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
pub(super) fn version(list: &'static NameList, name: &str) -> Option<(&'static str, &'static str)> {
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

/// NameList that a static part of glibc has for programs, by means of others: those have one argument more, a number,
/// in front of the others or behind them.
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

/// Leaves only those of the libraries of `BSD` that the program imports something from.
pub(super) fn libraries_for_freebsd(os: &Os, names: &[&str], libs: &mut Vec<String>) {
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
