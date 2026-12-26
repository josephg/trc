//! Direct ELF executable writer (x86-64 Linux, dynamically linked with glibc, and x86-64 FreeBSD). No linker, and
//! nothing of the target is needed here: symbols are looked up by name and version when the program starts. What
//! differs between the two is in `Os` and behind `bsd`.
use crate::{cg::*, glob::*, link::*, objs::*, unwind::*, util::*};
use std::sync::atomic::Ordering::*;

const PAGE: usize = 0x1000;
type Part = (&'static str, &'static str, &'static [u8]);
struct Os {
    interp: &'static [u8],
    libs: &'static Names,
    libc: &'static str,
    parts: &'static [Part],
    /// Imports of the entry point, besides `exit`: the one that it calls first, and what a program has to define itself
    start: &'static str,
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
/// `crt1.o` defines these two, not libc, which refers to them (libc does not even load without them); the loader fills
/// them in.
static FREEBSD: Os = Os {
    interp: b"/libexec/ld-elf.so.1\0",
    libs: &FBSD,
    libc: "libc.so.7",
    parts: &[],
    start: "atexit",
    vars: &["environ", "__progname"],
};
/// Libraries of FreeBSD that std and the crate libc name in any case: a program needs one only if it imports something
/// that begins so, or from the last what no other has.
pub const BSD: [(&str, &str, &str); 6] = [
    ("execinfo", "libexecinfo.so.1", "backtrace"),
    ("kvm", "libkvm.so.7", "kvm_"),
    ("memstat", "libmemstat.so.3", "memstat_"),
    ("procstat", "libprocstat.so.1", "procstat_"),
    ("devstat", "libdevstat.so.7", "devstat_"),
    ("util", "libutil.so.9", ""),
];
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
/// `lines`: where those behind the first begin, and the end.
struct Names {
    text: &'static str,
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
/// File and version of a name. `None` if it is newer than the table or not of the system's libraries: then any library
/// that the program has at the start will do. `list`: that table, for FreeBSD 14.4 by tools/fbsd.py. Does the C library
/// of the system have `name`? Most who import it are in std, which linkers find behind the static libraries: so it
/// takes no object file out of one of these.
pub fn of_system(g: &G, name: &str) -> bool {
    match g.target.os {
        "linux" => version(&GLIBC, name).is_some(),
        "freebsd" => version(&FBSD, name).is_some(),
        _ => false,
    }
}
fn version(list: &'static Names, name: &str) -> Option<(&'static str, &'static str)> {
    let s = list.text.as_bytes();
    let (mut lo, mut hi) = (0, list.lines.len() - 1);
    while lo < hi {
        let m = (lo + hi) / 2;
        // Behind the name: a space, its place, the end of the line.
        let (at, end) = (list.lines[m] as usize, list.lines[m + 1] as usize - 3);
        match s[at..end].cmp(name.as_bytes()) {
            std::cmp::Ordering::Equal => {
                return list.text[..list.lines[0] as usize - 1]
                    .split(' ')
                    .nth(s[end + 1] as usize - 33)
                    .unwrap()
                    .split_once(':')
            }
            std::cmp::Ordering::Less => lo = m + 1,
            _ => hi = m,
        }
    }
    None
}
/// Names that a static part of glibc has for programs, by means of others. Registers shift by one or a last argument is
/// 0.
const PARTS: [Part; 11] = {
    // xor esi, esi; xor edx, edx | mov rdx, rsi; mov rsi, rdi; mov edi, 1 | mov r8d, ecx; mov rcx, rdx; mov rdx, rsi;
    // mov esi, edi; mov edi, 1
    const STAT: &[u8] = &[0x48, 0x89, 0xf2, 0x48, 0x89, 0xfe, 0xbf, 1, 0, 0, 0];
    const AT: &[u8] = &[0x41, 0x89, 0xc8, 0x48, 0x89, 0xd1, 0x48, 0x89, 0xf2, 0x89, 0xfe, 0xbf, 1, 0, 0, 0];
    [
        ("atexit", "__cxa_atexit", &[0x31, 0xf6, 0x31, 0xd2]),
        ("at_quick_exit", "__cxa_at_quick_exit", &[0x31, 0xf6]),
        ("pthread_atfork", "__register_atfork", &[0x31, 0xc9]),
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
/// `DT_SONAME` of a library, or nothing if it has none.
fn soname(b: &[u8]) -> Option<String> {
    let n = |at: usize| Some(u64::from_le_bytes(b.get(at..at + 8)?.try_into().unwrap()) as usize);
    if b.get(..6)? != b"\x7fELF\x02\x01" || b.get(18..20)? != [62, 0] {
        return None;
    }
    let ph: Vec<(usize, usize, usize, usize)> = (0..n(56)? & 0xffff)
        .map(|i| {
            let p = n(32)? + i * 56;
            Some((n(p)? & 0xffff_ffff, n(p + 8)?, n(p + 16)?, n(p + 32)?))
        })
        .collect::<Option<_>>()?;
    let d = ph.iter().find(|p| p.0 == 2)?;
    let tag = |t: usize| {
        (0..d.3 / 16).find_map(|i| {
            let at = d.1 + i * 16;
            if n(at)? == t {
                n(at + 8)
            } else {
                None
            }
        })
    };
    let Some(s) = tag(14) else { return Some(String::new()) };
    let at = tag(5)?;
    let l = ph.iter().find(|p| p.0 == 1 && (p.2..p.2 + p.3).contains(&at))?;
    Some(String::from_utf8_lossy(b.get(at - l.2 + l.1 + s..)?.split(|c| *c == 0).next()?).into())
}
fn hash(s: &str) -> u32 {
    let mut h = 0u32;
    for c in s.bytes() {
        h = (h << 4).wrapping_add(c as u32);
        let g = h & 0xf000_0000;
        h = (h ^ g >> 24) & !g;
    }
    h
}

/// Size of the code that calls `rt_report`: for a panic, and for `panic::locate`.
const TELL: usize = 384;
/// Of the code around `main` and of `unwind_::attempt` and `unwinds`.
const AROUND: usize = 96;
/// Names of sections, each with a 0 behind it.
/// The numbers of the sections `.dynsym` and `.dynstr`.
const DYNSYM: u64 = 8;
const DYNSTR: u64 = 9;
/// Every part that is loaded has a section: `strip` leaves out what has none.
const SECTIONS: &[u8] = b"\0.text\0.rodata\0.got\0.dynamic\0.data\0.bss\0.interp\0.dynsym\0.dynstr\
    \0.rela.dyn\0.gnu.version_r\0.gnu.version\0.note.tag\0.hash\0.eh_frame_hdr\0.eh_frame\
    \0.gcc_except_table\0.tdata\0.tbss\0.symtab\0.strtab\0.shstrtab\0";
const DEBUG: &[u8] = b".debug_abbrev\0.debug_info\0.debug_line\0.debug_str\0";
pub fn link<C: Gen>(g: &G, cgs: &[C], fnpos: &VArr<(u32, u32)>, mut o: Order, threads: usize) -> (*mut u8, usize) {
    // Position-independent, like what rustc makes. The code always is; only pointers in data need the loader.
    let fnobjs = std::mem::take(&mut o.fnobjs);
    let bsd = g.target.os == "freebsd";
    let os = if bsd { &FREEBSD } else { &LINUX };
    let mut ext = externs(g, &o, false);
    live(g, cgs, &o, fnpos, &fnobjs, &mut ext);
    let (mut names, exit) = imports(g, &ext);
    let end = ending(g, &mut names, exit);
    let strong = names.len();
    let cells = cells(g, cgs, &o, &mut names);
    let mut weak = if cells.is_empty() {
        vec![]
    } else {
        weak(g, &cells, strong)
    };
    let (mut libs, archives) = natives(g, &soname);
    let (tries, full, unw, tables) = (o.tries, o.full, o.unw, o.unw || o.walk);
    let copied = copies(g, &o);
    let mut c = Objects::load(g, &archives, &mut names, most(g, &copied), &|n| version(os.libs, n).is_some());
    let mut import = |n| {
        names.iter().position(|x| *x == n).unwrap_or_else(|| {
            names.push(n);
            names.len() - 1
        })
    };
    let vars: Vec<usize> = os.vars.iter().map(|n| import(n)).collect();
    let start = import(os.start);
    let mut pan = Panics::new(g, cgs, &o, &mut names);
    let mut parts = vec![]; // import, the one behind it, code
    for i in 0..names.len() {
        if let Some(p) = os.parts.iter().find(|p| p.0 == names[i]) {
            let j = names.iter().position(|n| *n == p.1).unwrap_or_else(|| {
                names.push(p.1);
                names.len() - 1
            });
            parts.push((i, j, p.2));
        }
    }
    // Where the unwinder is, for a program that names it itself. Else it is opened when something panics.
    if names.iter().any(|n| n.starts_with("_Unwind_")) && !libs.iter().any(|l| l == "libgcc_s.so.1") {
        libs.push("libgcc_s.so.1".into());
    }
    if bsd {
        let lib = |n: &str| {
            if n.contains('@') || n.starts_with("_Unwind_") || version(os.libs, n).is_some() {
                None
            } else {
                BSD.iter().find(|x| n.starts_with(x.2))
            }
        };
        libs.retain(|l| BSD.iter().all(|x| x.1 != l) || names.iter().any(|n| lib(n).is_some_and(|x| x.1 == l)));
        // What libc has in its place always fails.
        if names.iter().any(|n| *n == "pthread_key_create")
            && !names.iter().any(|n| version(os.libs, n).is_some_and(|x| x.0 == "libthr.so.3"))
        {
            libs.push("libthr.so.3".into());
        }
    }
    let n = names.len();
    // Files and versions. As with a linker, libc comes last.
    let mut files: Vec<(&str, Vec<&str>)> = vec![];
    let mut vers: Vec<Option<(usize, usize)>> = vec![];
    // `#[link_name = "name@VERSION"]` asks for a certain one, as with any linker.
    // `name@` is one that need not be there: its address is 0 then.
    weak.extend((0..names.len()).filter(|i| names[*i].ends_with('@')));
    let mut known: Vec<_> = names
        .iter_mut()
        .map(|n| match n.split_once('@') {
            Some((a, "")) => {
                *n = a;
                None
            }
            None => version(os.libs, n),
            Some((a, v)) => {
                *n = a;
                Some((version(os.libs, a).map_or(os.libc, |x| x.0), v.trim_start_matches('@')))
            }
        })
        .collect();
    // If a version is not there the program does not start, so nothing is said of it.
    for &i in &weak {
        known[i] = None;
    }
    for pass in [false, true] {
        for (f, _) in known.iter().flatten() {
            if (*f == os.libc) == pass && files.iter().all(|x| x.0 != *f) {
                files.push((f, vec![]));
            }
        }
    }
    for k in &known {
        vers.push(k.map(|(f, v)| {
            let i = files.iter().position(|x| x.0 == f).unwrap();
            let l = &mut files[i].1;
            (
                i,
                l.iter().position(|x| *x == v).unwrap_or_else(|| {
                    l.push(v);
                    l.len() - 1
                }),
            )
        }));
    }
    let rpath = crate::linkargs::args().rpath.join(":");
    let ndyn = 12
        + !rpath.is_empty() as usize
        + files.len()
        + bsd as usize
        + libs.len()
        + 2 * c.calls[..3].iter().filter(|x| x.1 != 0).count();
    // After the code: a stub per import, for those whose address is taken; the panic routine; the entry point; `parts`;
    // what `AROUND` is for.
    let (panic, entry) = (n * 6, (n * 6 + 16 + pan.as_ref().map_or(0, |p| p.size(TELL))).next_multiple_of(8));
    // The state of the panic routine comes last in front of the data.
    let state = n * 8 + ndyn * 16 + vars.len() * 8;
    let ptrs = state + pan.is_some() as usize * 8;
    let around = entry + 48 + parts.len() * 24;
    let own_n = around + if tries || full { AROUND } else { 0 };
    let mut p = place(
        g,
        o,
        &fnobjs,
        fnpos,
        Shape {
            hdr: crate::macho::HDR,
            stub: 6,
            extra: own_n + if c.text == 0 { 0 } else { c.align + c.text },
            dhead: a(ptrs, c.align) + c.data,
            page: PAGE,
            desc: 0,
            each: copied,
            theirs: (c.calls[3].1, c.tls),
        },
    );
    if c.align > PAGE {
        fail(0, "unsupported: section of a C library with an alignment of more than a page");
    }
    (c.tb, c.db) = (a(p.extra + own_n, c.align), p.text + a(ptrs, c.align));
    for &(o, i) in &cells {
        p.oaddr[o] = (p.text + i * 8) as u64;
    }
    let (batches, bases, got) = (&p.batches[..], &p.bases[..], p.text);
    let own = |i: usize| {
        vars.iter()
            .position(|v| *v == i)
            .map(|k| (got + n * 8 + ndyn * 16 + k * 8) as u64)
    };
    let (stubs, panic, entry, around, own_end) =
        (p.extra, p.extra + panic, p.extra + entry, p.extra + around, p.extra + own_n);
    let code = |t: u32| code_at(g, batches, bases, &p.ipos, fnpos, stubs, 6, t);
    let part_of = |i: usize| code(RINST | g.uws[i].load(Relaxed));
    let main = if unw { around } else { code(*g.main) };
    if p.vend > 2 << 30 {
        fail(0, "program too large");
    }
    let ob = |i: usize| g.ob(i);
    crate::subt("place");
    // Tables for the loader, in the file after the data and mapped on their own.
    let mut strs = vec![0u8];
    let str = |s: &[u8], strs: &mut Vec<u8>| {
        let o = strs.len();
        strs.extend(s);
        strs.push(0);
        o
    };
    let mut sym = vec![0u8; 24];
    for (i, s) in names.iter().enumerate() {
        let o = str(s.as_bytes(), &mut strs) as u32;
        sym.extend(o.to_le_bytes());
        match own(i) {
            None => {
                sym.extend([if weak.contains(&i) { 0x22 } else { 0x12 }, 0, 0, 0]);
                sym.extend([0; 16]);
            }
            Some(v) => {
                sym.extend([0x11, 0, 1, 0]);
                sym.extend(v.to_le_bytes());
                sym.extend(8u64.to_le_bytes());
            }
        }
    }
    // A number per symbol (1: no version), and what the numbers mean.
    let first: Vec<usize> = files
        .iter()
        .scan(2, |n, f| {
            let x = *n;
            *n += f.1.len();
            Some(x)
        })
        .collect();
    let mut versym: Vec<u8> = vec![0, 0];
    for v in &vers {
        versym.extend((v.map_or(1, |(f, i)| first[f] + i) as u16).to_le_bytes());
    }
    let (mut need, mut dynamic): (Vec<u8>, Vec<u64>) = (vec![], vec![]);
    for l in &libs {
        dynamic.extend([1, str(l.as_bytes(), &mut strs) as u64]);
    }
    // DT_RUNPATH
    if !rpath.is_empty() {
        dynamic.extend([29, str(rpath.as_bytes(), &mut strs) as u64]);
    }
    // INIT_ARRAY and INIT_ARRAYSZ, the same of FINI and PREINIT
    for (&(at, size), tags) in c.calls.iter().zip([[25, 27], [26, 28], [32, 33]]) {
        if size != 0 {
            dynamic.extend([tags[0], (c.db + at) as u64, tags[1], size as u64]);
        }
    }
    for (i, (f, vs)) in files.iter().enumerate() {
        let (f, last) = (str(f.as_bytes(), &mut strs), i + 1 == files.len());
        dynamic.extend([1, f as u64]);
        need.extend(1u16.to_le_bytes());
        need.extend((vs.len() as u16).to_le_bytes());
        for v in [f, 16, if last { 0 } else { 16 + vs.len() * 16 }] {
            need.extend((v as u32).to_le_bytes());
        }
        for (j, v) in vs.iter().enumerate() {
            need.extend(hash(v).to_le_bytes());
            need.extend([0, 0]);
            need.extend(((first[i] + j) as u16).to_le_bytes());
            for v in [str(v.as_bytes(), &mut strs), if j + 1 < vs.len() { 16 } else { 0 }] {
                need.extend((v as u32).to_le_bytes());
            }
        }
    }
    let mut rela: Vec<u64> = vec![];
    let ours = |f: u32| owned(g, f, fnpos, &code, &p.oaddr);
    let place = |l: &Spot| match l {
        Spot::Sec(s, o) => c.at(*s, *o) as u64,
        Spot::Own(f) => ours(*f) as u64,
        Spot::Zero => 0,
    };
    // What the loader does for the pointer at `at` to import `i`.
    let bind = |at: u64, i: usize, add: u64| match c.local.get(&i) {
        Some(Spot::Zero) => [at, 0, 0],
        Some(l) => [at, 8, place(l) + add],
        None => [at, (i as u64 + 1) << 32 | 1, add],
    };
    let part = entry + 48; // `k`-th of `parts`: at `part + k * 24`
    for i in 0..n {
        let at = (got + i * 8) as u64;
        rela.extend(match parts.iter().position(|p| p.0 == i) {
            Some(k) => [at, 8, (part + k * 24) as u64],
            None if c.local.contains_key(&i) => bind(at, i, 0),
            None => [at, (i as u64 + 1) << 32 | 6, 0],
        });
    }
    for r in c.rels.iter().filter(|r| r.kind == K::Abs) {
        let at = c.at(r.sec, r.at as i64) as u64;
        rela.extend(match &r.to {
            To::Import(i) => bind(at, *i, r.add as u64),
            To::At(Spot::Zero) => [at, 0, 0],
            To::At(l) => [at, 8, (place(l) as i64 + r.add) as u64],
        });
    }
    let mut slots: Vec<(usize, u64)> = vec![];
    let mut numbers: Vec<(usize, u64)> = vec![];
    for &i in &p.objs {
        if p.oaddr[i] != 0 {
            let from = p.thread.bytes(i, p.oaddr[i]);
            for &(o, t, add) in &ob(i).relocs {
                if let Some(c) = cells.iter().find(|c| c.0 == t as usize) {
                    rela.extend(bind(from as u64 + o as u64, c.1, add as i32 as i64 as u64));
                    continue;
                }
                let (at, to) = (from + o as usize, |a: u64| a.wrapping_add_signed(add as i32 as i64));
                match number(p.oaddr[t as usize]) {
                    None => slots.push((at, to(p.oaddr[t as usize]))),
                    Some(n) => numbers.push((at, to(n))),
                }
            }
        }
    }
    slots.sort_unstable();
    slots.dedup();
    for s in &slots {
        rela.extend([s.0 as u64, 8, s.1]);
    }
    let (mfile, maddr) = (p.dend, p.vend); // file offset and address
    let (osym, ostr) = (32, 32 + sym.len());
    let orela = a(ostr + strs.len(), 8);
    let oneed = orela + rela.len() * 8;
    let over = oneed + need.len();
    // FreeBSD's loader wants a hash table to know the number of symbols, and to find ours: one list, of these alone.
    let note = a(over + versym.len(), 4);
    if bsd {
        versym.resize(note - over, 0);
        let mut h = vec![0u32; n + 4];
        (h[0], h[1]) = (1, n as u32 + 1);
        for &v in &vars {
            h[v + 4] = h[2];
            h[2] = v as u32 + 1;
        }
        versym.extend(NOTE.iter().chain(&h).flat_map(|x| x.to_le_bytes()));
        dynamic.extend([4, (maddr + note + 24) as u64]);
    }
    // The panic routine, where it goes on with `__unwind_start`, has the frame of `push rbp; mov rbp, rsp`.
    let catch = |pad| {
        if bsd {
            vec![kind::BSD, kind::TRY, pad]
        } else {
            vec![kind::TRY, pad]
        }
    };
    let (mut ehf, l, mut eh) = (
        0..0,
        [
            (stubs, 0, vec![]),
            (panic, 0x42, vec![]),
            (entry, NONE, vec![]),
            (around, 1 << 7, catch(8)),
            (around + 32, 1 << 7 | 5, catch(28)),
            (around + 80, 0, vec![]),
            (own_end, NONE, vec![]),
        ]
        .map(|x| (x.0 as u32, x.1, x.2)),
        None,
    );
    if tables {
        versym.resize(a(over + versym.len(), 4) - over, 0);
        let at = over + versym.len();
        let t = Eh::new(cgs, batches, bases, &l, own_end as u32, !unw, threads);
        ehf = at..at + t.sizes().0;
        eh = Some((t, at));
    }
    crate::subt("tables");
    let msize = eh.as_ref().map_or(over + versym.len(), |(t, at)| at + t.sizes().1);
    // Behind what is loaded: the names of the fns, the table of them, and the sections that say where both are.
    let symbols = g.symbols.then(|| {
        let more = [
            (stubs, "stubs"),
            (panic, "panicked"),
            (entry, "_start"),
            (around, "start"),
            (around + 32, "__rust_try"),
            (own_end, ""),
        ];
        crate::symbols::symbols(g, batches, bases, &p.ipos, fnpos, &more, threads)
    });
    crate::subt(" symbols");
    // And with `-g` four more, with the lines.
    let lines = symbols
        .as_ref()
        .filter(|_| g.lines)
        .map(|s| crate::lines::tables(g, cgs, batches, bases, s, 0, true, threads));
    crate::subt(" lines");
    let (thread, many) = (&p.thread, p.thread.size != 0);
    let sections = 13 + bsd as usize * 2 + if tables { 3 } else { 0 } + many as usize * 3;
    let heads = sections + 3 + if lines.is_some() { 4 } else { 0 };
    let snames = [SECTIONS, if lines.is_some() { DEBUG } else { &[] }].concat();
    let loaded = mfile + msize;
    let syms_at = a(loaded, 8);
    let total = symbols.as_ref().map_or(loaded, |s| {
        a(syms_at + s.n * 24 + 24 + s.text + snames.len() + lines.as_ref().map_or(0, |l| l.size()), 8) + heads * 64
    });
    let site = Around::new(cgs, batches, bases, total, threads);
    let img = Img(site.img.0);
    crate::subt(" room");
    let put = |off: usize, b: &[u8]| unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), img.0.add(off), b.len()) };
    let put64 = |off: usize, v: &[u64]| {
        for (i, x) in v.iter().enumerate() {
            put(off + i * 8, &x.to_le_bytes());
        }
    };
    // Headers.
    let mut h: Vec<u8> = b"\x7fELF\x02\x01\x01\0\0\0\0\0\0\0\0\0".to_vec();
    if bsd {
        h[7] = 9;
    }
    let nph = 7 + bsd as usize + tables as usize + many as usize;
    let mut phdrs: Vec<(u32, u32, usize, usize, usize, usize, usize)> = vec![
        // type, flags, file offset, address, size in the file, in memory, alignment
        (6, 4, 64, 64, 56 * nph, 56 * nph, 8),
        (3, 4, mfile, maddr, os.interp.len(), os.interp.len(), 1),
        (1, 5, 0, 0, p.at, p.at, PAGE),
        (1, 6, p.text, p.text, p.dat - p.text, p.vend - p.text, PAGE.max(p.most)),
        (1, 4, mfile, maddr, msize, msize, PAGE),
        (2, 6, got + n * 8, got + n * 8, ndyn * 16, ndyn * 16, 8),
        (0x6474_e551, 6, 0, 0, 0, crate::linkargs::args().stack.unwrap_or(0) as usize, 16),
    ];
    if many {
        phdrs.push((7, 4, thread.at, thread.at, thread.file, thread.size, thread.align));
    }
    if bsd {
        phdrs.push((4, 4, mfile + note, maddr + note, 24, 24, 4));
    }
    if tables {
        phdrs.push((0x6474_e550, 4, mfile + ehf.start, maddr + ehf.start, ehf.len(), ehf.len(), 4));
    }
    h.extend(3u16.to_le_bytes());
    h.extend(62u16.to_le_bytes());
    h.extend(1u32.to_le_bytes());
    for v in [entry as u64, 64, if symbols.is_some() { total - heads * 64 } else { 0 } as u64] {
        h.extend(v.to_le_bytes());
    }
    h.extend(0u32.to_le_bytes());
    for v in if symbols.is_some() {
        [64u16, 56, nph as u16, 64, heads as u16, sections as u16 + 2]
    } else {
        [64, 56, nph as u16, 64, 0, 0]
    } {
        h.extend(v.to_le_bytes());
    }
    for &(t, f, off, va, fs, ms, al) in &phdrs {
        h.extend(t.to_le_bytes());
        h.extend(f.to_le_bytes());
        for v in [off as u64, va as u64, va as u64, fs as u64, ms as u64, al as u64] {
            h.extend(v.to_le_bytes());
        }
    }
    put(0, &h);
    // Stubs, panic routine (the stack may be misaligned: a leaf can trap), entry point.
    let rel = |at: usize, to: usize| put(at, &(to as i32 - at as i32 - 4).to_le_bytes());
    for i in 0..n {
        put(stubs + i * 6, &[0xff, 0x25]);
        rel(stubs + i * 6 + 2, got + i * 8);
    }
    for (k, &(_, j, c)) in parts.iter().enumerate() {
        let at = part + k * 24;
        put(at, c);
        put(at + c.len(), &[0xff, 0x25]);
        rel(at + c.len() + 2, got + j * 8);
    }
    // and rsp, -16; mov edi, 101; call [exit] or [abort]
    // push rbp; mov rbp, rsp; and rsp, -16; call __unwind_start
    let begin = |at: usize, w: &mut Vec<u8>| {
        w.extend([0x55, 0x48, 0x89, 0xe5, 0x48, 0x83, 0xe4, 0xf0, 0xe8]);
        let d = part_of(0) as i32 - (at + w.len() + 4) as i32;
        w.extend(d.to_le_bytes());
    };
    let quit = |at: usize| {
        put(at, &[0x48, 0x83, 0xe4, 0xf0, 0xbf, 101, 0, 0, 0, 0xff, 0x15]);
        rel(at + 11, got + end * 8);
    };
    if let Some(q) = &mut pan {
        let table = panic + TELL;
        q.t.place(bases, table);
        put(table, &q.t.b);
        for (at, asks) in [(panic, 2), (panic + TELL / 2, 1)] {
            // sub rsp, 136; then all registers but rsp go there; `rt_report(registers, return address, rsp, table,
            // write, state)`
            let mut w: Vec<u8> = vec![0x48, 0x81, 0xec, 136, 0, 0, 0];
            for r in (0..16u8).filter(|r| *r != 4) {
                w.extend([0x48 | r >> 3 << 2, 0x89, 0x44 | (r & 7) << 3, 0x24, r * 8]);
            }
            // mov rdi, rsp; mov rsi, [rsp+136]; lea rdx, [rsp+144]; mov rbx, rsp; and rsp, -16
            w.extend([
                0x48, 0x89, 0xe7, 0x48, 0x8b, 0xb4, 0x24, 136, 0, 0, 0, 0x48, 0x8d, 0x94, 0x24, 144, 0, 0, 0, 0x48,
                0x89, 0xe3, 0x48, 0x83, 0xe4, 0xf0,
            ]);
            let far = |w: &mut Vec<u8>, op: &[u8], to: usize| {
                w.extend(op);
                let d = to as i32 - (at + w.len() + 4) as i32;
                w.extend(d.to_le_bytes());
            };
            far(&mut w, &[0x48, 0x8d, 0x0d], table);
            if asks == 2 {
                far(&mut w, &[0x4c, 0x8d, 0x05], part_of(3));
            } else {
                far(&mut w, &[0x4c, 0x8b, 0x05], got + q.write * 8);
            }
            far(&mut w, &[0x4c, 0x8d, 0x0d], got + state + asks);
            far(&mut w, &[0xe8], code(q.report));
            // As if the check had called it.
            if asks == 2 {
                w.extend([0x48, 0x89, 0xdc, 0x48, 0x8b, 0x5c, 0x24, 24, 0x48, 0x81, 0xc4, 136, 0, 0, 0]);
                begin(at, &mut w);
                debug_assert!(w.len() <= TELL / 2);
                put(at, &w);
                continue;
            }
            // test eax, eax; jne: abort
            w.extend([0x85, 0xc0, 0x75, 16]);
            // mov rsp, rbx; mov rbx, [rsp+24]; add rsp, 136; ret
            w.extend([0x48, 0x89, 0xdc, 0x48, 0x8b, 0x5c, 0x24, 24, 0x48, 0x81, 0xc4, 136, 0, 0, 0, 0xc3]);
            far(&mut w, &[0xff, 0x15], got + q.abort * 8);
            debug_assert!(w.len() <= TELL / 2, "{}", w.len());
            put(at, &w);
        }
    } else if full {
        let mut w = vec![];
        begin(panic, &mut w);
        put(panic, &w);
    } else {
        quit(panic);
    }
    if unw {
        // push rax; call main; 1: pop rcx; ret. Pad: mov rdi, rax; call __unwind_main; mov eax, 101; jmp 1b
        put(
            around,
            &[0x50, 0xe8, 0, 0, 0, 0, 0x59, 0xc3, 0x48, 0x89, 0xc7, 0xe8, 0, 0, 0, 0, 0xb8, 101, 0, 0, 0, 0xeb, 0xef],
        );
        rel(around + 2, code(*g.main));
        rel(around + 12, part_of(1));
    }
    if tries {
        // push rbx; push r12; push rax; mov rbx, rsi; mov r12, rdx; mov rax, rdi; mov rdi, rsi; call rax; xor eax, eax;
        // 1: pop rcx; pop r12; pop rbx; ret. Pad: mov rsi, rax; mov rdi, rbx; call r12; mov eax, 1; jmp 1b
        put(
            around + 32,
            &[
                0x53, 0x41, 0x54, 0x50, 0x48, 0x89, 0xf3, 0x49, 0x89, 0xd4, 0x48, 0x89, 0xf8, 0x48, 0x89, 0xf7, 0xff,
                0xd0, 0x31, 0xc0, 0x59, 0x41, 0x5c, 0x5b, 0xc3, 0x90, 0x90, 0x90, 0x48, 0x89, 0xc6, 0x48, 0x89, 0xdf,
                0x41, 0xff, 0xd4, 0xb8, 1, 0, 0, 0, 0xeb, 0xe8,
            ],
        );
    }
    if bsd {
        // What `crt1.o` does, rdi: argc, argv, envp; rsi: what the loader wants to have called at the end. Libraries
        // since 14.0 have `__libc_start1` for this. xor ebp, ebp; mov rbx, rdi; and rsp, -16; mov rdi, rsi; call
        // [atexit]; mov edi, [rbx]; lea rsi, [rbx+8]; lea rdx, [rsi+rdi*8+8]; call main; mov edi, eax; call [exit]; ud2
        put(entry, &[0x31, 0xed, 0x48, 0x89, 0xfb, 0x48, 0x83, 0xe4, 0xf0, 0x48, 0x89, 0xf7, 0xff, 0x15]);
        rel(entry + 14, got + start * 8);
        put(entry + 18, &[0x8b, 0x3b, 0x48, 0x8d, 0x73, 0x08, 0x48, 0x8d, 0x54, 0xfe, 0x08, 0xe8]);
        rel(entry + 30, main);
        put(entry + 34, &[0x89, 0xc7, 0xff, 0x15]);
        rel(entry + 38, got + exit * 8);
        put(entry + 42, &[0x0f, 0x0b]);
    } else {
        // xor ebp, ebp; mov r9, rdx; pop rsi; mov rdx, rsp; and rsp, -16; push rax; push rsp; xor r8d, r8d; xor ecx,
        // ecx; lea rdi, [main]; call [__libc_start_main]; hlt
        put(
            entry,
            &[
                0x31, 0xed, 0x49, 0x89, 0xd1, 0x5e, 0x48, 0x89, 0xe2, 0x48, 0x83, 0xe4, 0xf0, 0x50, 0x54, 0x45, 0x31,
                0xc0, 0x31, 0xc9, 0x48, 0x8d, 0x3d,
            ],
        );
        rel(entry + 23, main);
        put(entry + 27, &[0xff, 0x15]);
        rel(entry + 29, got + start * 8);
        put(entry + 33, &[0xf4]);
    }
    (c.calls[3].1, c.tls) = (thread.size, thread.align);
    c.put(img.0, &ours, &|i| (stubs + i * 6) as i64, &|i| (got + i * 8) as i64);
    for &i in &p.objs {
        if p.oaddr[i] != 0 && p.oaddr[i] < p.dend as u64 {
            put(p.oaddr[i] as usize, &ob(i).bytes);
        }
    }
    for &(i, at) in thread.objs.iter().filter(|x| x.1 < thread.at + thread.file) {
        put(at, &ob(i).bytes);
    }
    for (at, n) in &numbers {
        put(*at, &n.to_le_bytes());
    }
    crate::subt(" objects");
    let m = maddr as u64;
    // After the files: STRTAB, SYMTAB, STRSZ, SYMENT, RELA, RELASZ, RELAENT, FLAGS_1 (PIE), VERSYM, VERNEED,
    // VERNEEDNUM, NULL
    dynamic.extend([
        5,
        m + ostr as u64,
        6,
        m + osym as u64,
        10,
        strs.len() as u64,
        11,
        24,
        7,
        m + orela as u64,
        8,
        rela.len() as u64 * 8,
        9,
        24,
        0x6fff_fffb,
        0x0800_0000,
        0x6fff_fff0,
        m + over as u64,
        0x6fff_fffe,
        m + oneed as u64,
        0x6fff_ffff,
        files.len() as u64,
        0,
        0,
    ]);
    debug_assert_eq!(dynamic.len(), ndyn * 2);
    put64(got + n * 8, &dynamic);
    put(mfile, os.interp);
    put(mfile + osym, &sym);
    put(mfile + ostr, &strs);
    put64(mfile + orela, &rela);
    put(mfile + oneed, &need);
    put(mfile + over, &versym);
    if let Some((t, at)) = &eh {
        t.write(unsafe { img.0.add(mfile + at) }, maddr + at, if unw { part_of(2) } else { 0 }, &code, threads);
    }
    crate::subt(" unwind");
    if let Some(s) = &symbols {
        let names = syms_at + 24 + s.n * 24;
        put(syms_at, &[0; 24]);
        // Of a local fn in the first section.
        s.write(&img, syms_at + 24, names, threads, |x, name| {
            let mut e = [0u8; 24];
            e[..4].copy_from_slice(&name.to_le_bytes());
            (e[4], e[6]) = (2, 1);
            e[8..16].copy_from_slice(&(x.at as u64).to_le_bytes());
            e[16..].copy_from_slice(&((x.end - x.at) as u64).to_le_bytes());
            e
        });
        crate::subt(" symbols copied");
        put(names + s.text, &snames);
        let at = |n: &[u8]| {
            snames
                .windows(n.len() + 1)
                .position(|x| x[..n.len()] == *n && x[n.len()] == 0)
                .unwrap() as u64
        };
        // Name and type, flags, address, place in the file, size, the other section and how many are local, alignment,
        // size of an entry.
        let own = |name: &[u8], kind: u64| at(name) | kind << 32;
        let code = (crate::macho::HDR, p.cstart - crate::macho::HDR);
        let mut heads: Vec<u64> = vec![0; 8];
        heads.extend([own(b".text", 1), 6, code.0 as u64, code.0 as u64, code.1 as u64, 0, 16, 0]);
        // Loaded where it is in the file.
        heads.extend([own(b".rodata", 1), 2, p.cstart as u64, p.cstart as u64, (p.at - p.cstart) as u64, 0, 1, 0]);
        let (dyns, data) = (got + n * 8, got + n * 8 + ndyn * 16);
        heads.extend([own(b".got", 1), 3, got as u64, got as u64, n as u64 * 8, 0, 8, 8]);
        heads.extend([own(b".dynamic", 6), 3, dyns as u64, dyns as u64, ndyn as u64 * 16, DYNSTR, 8, 16]);
        heads.extend([
            own(b".data", 1),
            3,
            data as u64,
            data as u64,
            (if many { thread.at } else { p.dat } - data) as u64,
            0,
            1,
            0,
        ]);
        heads.extend([own(b".bss", 8), 3, p.dat as u64, p.dat as u64, (p.vend - p.dat) as u64, 0, 1, 0]);
        // What the loader and the unwinder read: begins and ends there, the other section and a number of its own,
        // alignment, size of an entry.
        let mut read = |name: &[u8], kind: u64, from: usize, to: usize, other: u64, align: u64, entry: u64| {
            heads.extend([
                own(name, kind),
                2,
                (maddr + from) as u64,
                (mfile + from) as u64,
                (to - from) as u64,
                other,
                align,
                entry,
            ])
        };
        read(b".interp", 1, 0, os.interp.len(), 0, 1, 0);
        read(b".dynsym", 11, osym, ostr, DYNSTR | 1 << 32, 8, 24);
        read(b".dynstr", 3, ostr, ostr + strs.len(), 0, 1, 0);
        read(b".rela.dyn", 4, orela, oneed, DYNSYM, 8, 24);
        read(b".gnu.version_r", 0x6fff_fffe, oneed, over, DYNSTR | (files.len() as u64) << 32, 1, 0);
        read(b".gnu.version", 0x6fff_ffff, over, over + sym.len() / 12, DYNSYM, 2, 2);
        if bsd {
            read(b".note.tag", 7, note, note + 24, 0, 4, 0);
            read(b".hash", 5, note + 24, over + versym.len(), DYNSYM, 4, 4);
        }
        if let Some((t, at)) = &eh {
            let (head, size) = t.sizes();
            read(b".eh_frame_hdr", 1, *at, at + head, 0, 4, 0);
            read(b".eh_frame", 1, at + head, at + size - t.rows(), 0, 4, 0);
            read(b".gcc_except_table", 1, at + size - t.rows(), at + size, 0, 1, 0);
        }
        // Also SHF_TLS. Then the rest of the data.
        if many {
            let end = (thread.at + thread.file) as u64;
            for (n, kind, from, size) in
                [(&b".tdata"[..], 1, thread.at as u64, thread.file), (b".tbss", 8, end, thread.size - thread.file)]
            {
                heads.extend([own(n, kind), 0x403, from, from, size as u64, 0, thread.align as u64, 0]);
            }
            heads.extend([own(b".data", 1), 3, end, end, p.dat as u64 - end, 0, 1, 0]);
        }
        debug_assert_eq!(heads.len(), sections * 8);
        heads.extend([
            own(b".symtab", 2),
            0,
            0,
            syms_at as u64,
            24 + s.n as u64 * 24,
            (sections as u64 + 1) | (s.n as u64 + 1) << 32,
            8,
            24,
        ]);
        heads.extend([own(b".strtab", 3), 0, 0, names as u64, s.text as u64, 0, 1, 0]);
        heads.extend([own(b".shstrtab", 3), 0, 0, (names + s.text) as u64, snames.len() as u64, 0, 1, 0]);
        if let Some(l) = &lines {
            // The names of fns are there once, for both tables. SHF_MERGE and SHF_STRINGS, as others have them.
            heads.extend([own(b".debug_str", 1), 0x30, 0, names as u64, s.text as u64, 0, 1, 1]);
            let mut from = names + s.text + snames.len();
            l.write(&img, from, threads);
            for (n, size) in crate::lines::SECTIONS.iter().zip(l.sizes()) {
                heads.extend([own(format!(".{n}").as_bytes(), 1), 0, 0, from as u64, size as u64, 0, 1, 0]);
                from += size;
            }
        }
        put64(total - heads.len() * 8, &heads);
    }
    crate::subt(" lines copied");
    drop((lines, symbols, eh));
    crate::subt("data");
    // Code: copy and relocate per batch.
    each(threads, bases, |i| {
        let b = &batches[i];
        let c = &cgs[b.worker as usize];
        let o = site.copy(cgs, b, i, bases[i]);
        for r in &c.relocs()[b.r0 as usize..b.r1 as usize] {
            let w = (r.at - b.start) as usize;
            let x = r.target & 0x3fff_ffff;
            let t = match r.target >> 30 {
                0 if x & RINST == 0
                    && g.fns[x as usize].body == 0
                    && g.fns[x as usize].import & crate::attr::OWN == 0 =>
                {
                    got + g.fns[x as usize].import as usize * 8
                }
                1 => p.oaddr[x as usize] as usize,
                2 => match x {
                    0 => panic,
                    1 => panic + TELL / 2,
                    _ => around + 32,
                },
                _ => code(x),
            };
            // Code of an image that was made when `x` was only declared goes through a slot, which there is none of
            // now: `call [rip + n]` and `mov r, [rip + n]`.
            if r.target >> 30 == 0
                && x & RINST == 0
                && g.fns[x as usize].body == 0
                && x < g.base.fns
                && g.fns[x as usize].import & crate::attr::OWN != 0
            {
                unsafe {
                    let p = o.add(w - 2);
                    if *p == 0xff && *p.add(1) == 0x15 {
                        *p = 0x67;
                        *p.add(1) = 0xe8;
                    } else if *p == 0x8b && *p.add(1) & 0xc7 == 5 {
                        *p = 0x8d;
                    }
                }
            }
            // `lea r, [rip + n]` becomes `mov r, n`.
            if let (1, Some(n)) = (r.target >> 30, number(t as u64)) {
                if n & THREAD != 0 {
                    unsafe {
                        (o.add(w) as *mut i32).write_unaligned(n as i32);
                    }
                    continue;
                }
                unsafe {
                    let p = o.add(w - 3);
                    let q = *p.add(2) >> 3 & 7;
                    (*p, *p.add(1), *p.add(2)) = (0x48 | *p >> 2 & 1, 0xc7, 0xc0 | q);
                    (o.add(w) as *mut i32).write_unaligned(n as i32);
                }
                continue;
            }
            unsafe {
                (o.add(w) as *mut i32).write_unaligned(t as i32 - (bases[i] + w + 4) as i32);
            }
        }
    });
    (img.0, total)
}
