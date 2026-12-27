//! Object files of C compilers in static libraries (ELF x86-64, Mach-O arm64): which of them a program needs, and their
//! sections and relocations in one form for both. Sections that are not written go behind the code, the others in front
//! of our data. What one of them defines is an import with a place of its own in the program.
use crate::{glob::*, link::align_up};
use std::collections::HashMap;

type Name = &'static str;
/// Where something is: section and offset, a fn or static of ours (as in `G::exports`), or address 0.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    Sec(usize, i64),
    Own(LinkedBits),
    Zero,
}
#[derive(Clone, Copy, Debug)]
pub enum To {
    At(Spot),
    Import(usize),
}
/// S: address of the symbol, A: addend, P: place, G: place of the pointer to the symbol. `Abs`: S + A, 8 bytes; `Rel`:
/// S + A - P, 4 bytes; `Rel8`: 8 bytes; `Got`: G + A - P. The others are those of ARM.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum K {
    Abs,
    Rel,
    Rel8,
    Got,
    Branch,
    Page,
    Off,
    GotPage,
    GotOff,
    // S + A minus the other symbol, in so many bytes
    Diff(To2, u8),

    // of a thread-local variable: its distance from the thread pointer; the load of that from the GOT; a call for its
    // address, or for the start of all
    Tp,
    TpLoad,
    TpCall,
    TpStart,

    // on macOS: the place of its descriptor, for a load from there; how far its first value is behind those of all
    TlvOff,
    TlvAt,
}
/// The symbol that is subtracted: section and offset.
pub type To2 = (usize, i64);
pub struct Rel {
    pub sec: usize,
    pub at: usize,
    pub kind: K,
    pub to: To,
    pub add: i64,
}
struct Sec {
    bytes: &'static [u8],
    size: usize,
    align: usize,
    data: bool,
    at: usize,
    /// A list of fns that the loader calls: before `main` (0), at the end (1) or before all of the first (2), and which
    /// come first; or what each thread gets a copy of (3), with 1 if it is zeros, and on macOS the descriptors of that
    /// (4).
    calls: Option<(u8, u32)>,
}
#[derive(Default)]
pub struct Objects {
    secs: Vec<Sec>,
    pub rels: Vec<Rel>,
    // sizes and alignment of the two parts, and where they are
    pub text: usize,
    pub data: usize,
    pub align: usize,
    pub tb: usize,
    pub db: usize,
    /// The lists of fns to call, see `Sec::calls`: where in the data and the size, 0 if there are none.
    pub calls: [(usize, usize); 5],
    /// The alignment of what each thread gets a copy of, `calls[3]`.
    pub tls: usize,
    /// Imports that are in the program.
    pub local: HashMap<usize, Spot>,
}

#[derive(Clone, Copy)]
enum Def {
    None { weak: bool },
    Sec(usize, i64),
    Common(usize, usize),
    Zero,
}
struct Sym {
    name: Name,
    def: Def,
    global: bool,
    weak: bool,
}
/// Relocation as read: the symbol by its number, or a section of the file and an offset.
enum Raw {
    Sym(usize),
    Sec(usize, i64),
}
/// An object file. Sections that are left out have `None`.
struct File {
    path: String,
    secs: Vec<Option<Sec>>,
    syms: Vec<Sym>,
    rels: Vec<(usize, usize, K, Raw, i64)>,
}

fn n16(b: &[u8], at: usize) -> usize {
    u16::from_le_bytes(b[at..at + 2].try_into().unwrap()) as usize
}
fn n32(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
fn n64(b: &[u8], at: usize) -> usize {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap()) as usize
}
fn text(b: &'static [u8], at: usize) -> Name {
    std::str::from_utf8(b[at..].split(|c| *c == 0).next().unwrap()).unwrap_or("?")
}
fn no(path: &str, m: &str) -> ! {
    fail(0, format!("unsupported: {m} in `{path}`"))
}

fn elf(path: String, b: &'static [u8], bsd: bool) -> File {
    if n16(b, 16) != 1 || n16(b, 18) != 62 {
        no(&path, "an object file for another target");
    }
    let (sh, n) = (n64(b, 40), n16(b, 60));
    let sec = |i: usize| {
        let p = sh + i * 64;
        (
            n32(b, p),
            n32(b, p + 4),
            n64(b, p + 8),
            n64(b, p + 24),
            n64(b, p + 32),
            n32(b, p + 40),
            n32(b, p + 44),
            n64(b, p + 48),
        )
    };
    let names = sec(n16(b, 62)).3;
    let mut f = File { path, secs: vec![], syms: vec![], rels: vec![] };
    for i in 0..n {
        let (nm, ty, fl, off, size, _, _, al) = sec(i);
        let nm = text(b, names + nm);
        let local = fl & 0x400 != 0;
        // A fn without any code, as clang makes one that is never to be reached, may still be referred to.
        let plain = matches!(ty, 1 | 8) && !local;
        let keep = fl & 2 != 0 && (size != 0 || plain) && nm != ".eh_frame" && !nm.starts_with(".note");
        let calls = if local {
            Some((3, (ty == 8) as u32))
        } else {
            (matches!(ty, 14..=16) && !bsd)
                .then(|| ([0, 1, 2][ty - 14], nm.rsplit('.').next().unwrap().parse().unwrap_or(1 << 16)))
        };
        if keep && bsd && matches!(ty, 14 | 16) {
            no(&f.path, "code that runs before `main`");
        }
        if keep && !local && calls.is_some() && size % 8 != 0 {
            no(&f.path, "an odd list of fns");
        }
        f.secs.push(keep.then(|| Sec {
            bytes: if ty == 8 { &[] } else { &b[off..off + size] },
            size,
            align: al.max(1),
            data: fl & 1 != 0,
            at: 0,
            calls,
        }));
    }
    for i in 0..n {
        let (_, ty, _, off, size, link, _, _) = sec(i);
        if ty != 2 {
            continue;
        }
        let strs = sec(link).3;
        for p in (off..off + size).step_by(24) {
            let (info, x, v) = (b[p + 4], n16(b, p + 6), n64(b, p + 8));
            if info & 15 == 10 {
                no(&f.path, "a fn chosen at the start");
            }
            let weak = info >> 4 == 2;
            let def = match x {
                0 => Def::None { weak },
                0xfff1 if v == 0 => Def::Zero,
                0xfff1 => Def::Zero,
                0xfff2 => Def::Common(n64(b, p + 16), v),
                0xffff => no(&f.path, "so many sections"),
                _ => Def::Sec(x, v as i64),
            };
            f.syms
                .push(Sym { name: text(b, strs + n32(b, p)), def, global: info >> 4 != 0, weak });
        }
    }
    for i in 0..n {
        let (_, ty, _, off, size, _, to, _) = sec(i);
        if ty == 9 && f.secs[to].is_some() {
            no(&f.path, "relocations without addends");
        }
        if ty != 4 || f.secs[to].is_none() {
            continue;
        }
        for p in (off..off + size).step_by(24) {
            let (at, ty, sym, add) = (n64(b, p), n32(b, p + 8), n32(b, p + 12), n64(b, p + 16) as i64);
            let kind = match ty {
                0 => continue,
                1 => K::Abs,
                2 | 4 => K::Rel,
                24 => K::Rel8,
                9 | 41 | 42 => K::Got,
                23 | 21 => K::Tp,
                22 => K::TpLoad,
                19 => K::TpCall,
                20 => K::TpStart,
                10 | 11 => no(&f.path, "code that is not position-independent (compile it with -fPIC)"),
                _ => no(&f.path, &format!("relocation {ty}")),
            };
            // The calls behind these are taken out with them.
            if f.syms[sym].name == "__tls_get_addr" {
                continue;
            }
            f.rels.push((to, at, kind, Raw::Sym(sym), add));
            // A pointer in constants is filled in when the program starts.
            if kind == K::Abs {
                let s = f.secs[to].as_mut().unwrap();
                if !s.data {
                    s.data = true;
                }
            }
        }
    }
    f
}
fn macho(path: String, b: &'static [u8]) -> File {
    if n32(b, 0) != 0xFEED_FACF || n32(b, 4) != 0x0100_000C || n32(b, 12) != 1 {
        no(&path, "an object file for another target");
    }
    let mut f = File { path, secs: vec![], syms: vec![], rels: vec![] };
    let mut at = 32;
    let (mut tab, mut l) = ((0, 0, 0), vec![]);
    for _ in 0..n32(b, 16) {
        if n32(b, at) == 0x19 {
            for i in 0..n32(b, at + 64) {
                let p = at + 72 + i * 80;
                l.push((n64(b, p + 32), n32(b, p + 56), n32(b, p + 60)));
                let (sect, seg, size, off, fl) =
                    (text16(b, p), text16(b, p + 16), n64(b, p + 40), n32(b, p + 48), n32(b, p + 64));
                let keep = size != 0 && !matches!(seg, "__LD" | "__DWARF" | "__LLVM") && sect != "__eh_frame";
                if keep && matches!(fl & 255, 10 | 22) {
                    no(&f.path, "code that runs before `main`");
                }
                if keep && matches!(fl & 255, 20 | 21) {
                    no(&f.path, "thread-local data");
                }
                let zero = matches!(fl & 255, 1 | 12 | 18);
                f.secs.push(keep.then(|| Sec {
                    bytes: if zero { &[] } else { &b[off..off + size] },
                    size,
                    align: 1 << n32(b, p + 52),
                    data: seg != "__TEXT",
                    at: 0,
                    calls: match fl & 255 {
                        9 => Some((0, 0)),
                        k @ (17 | 18) => Some((3, k as u32 - 17)),
                        19 => Some((4, 0)),
                        _ => None,
                    },
                }));
            }
        }
        if n32(b, at) == 2 {
            tab = (n32(b, at + 8), n32(b, at + 12), n32(b, at + 16));
        }
        at += n32(b, at + 4);
    }
    for i in 0..tab.1 {
        let p = tab.0 + i * 16;
        let (ty, x, d, v) = (b[p + 4], b[p + 5] as usize, n16(b, p + 6), n64(b, p + 8));
        let name = text(b, tab.2 + n32(b, p));
        let def = if ty & 0xe0 != 0 {
            Def::Zero
        } else {
            match ty & 14 {
                0 if v != 0 => Def::Common(v, 1 << (d >> 8 & 15)),
                0 => Def::None { weak: false },
                14 => Def::Sec(x - 1, v as i64 - l[x - 1].0 as i64),
                _ => Def::Zero,
            }
        };
        f.syms.push(Sym {
            name: name.strip_prefix('_').unwrap_or(name),
            def,
            global: ty & 0xe0 == 0 && ty & 1 != 0,
            weak: d & 0x80 != 0 && ty & 14 == 14,
        });
    }
    for (i, &(_, off, n)) in l.iter().enumerate() {
        let Some(s) = &f.secs[i] else { continue };
        let bytes = s.bytes;
        let (mut add, mut minus) = (0i64, None);
        for p in (off..off + n * 8).step_by(8) {
            let (at, w) = (n32(b, p), n32(b, p + 4));
            let (num, len, ext, ty) = (w & 0xff_ffff, w >> 25 & 3, w >> 27 & 1 != 0, w >> 28);
            let raw = |v: i64| {
                if ext {
                    (Raw::Sym(num), v)
                } else {
                    (Raw::Sec(num - 1, v - l[num - 1].0 as i64), 0)
                }
            };
            let inplace = || {
                if len == 3 {
                    n64(bytes, at) as i64
                } else {
                    n32(bytes, at) as i32 as i64
                }
            };
            let (kind, (to, a)) = match ty {
                10 => {
                    add = ((num as i64) << 40) >> 40;
                    continue;
                }
                1 => {
                    minus = Some(match raw(0).0 {
                        Raw::Sym(s) => match f.syms[s].def {
                            Def::Sec(s, o) => (s, o),
                            _ => no(&f.path, "the difference to a symbol from elsewhere"),
                        },
                        Raw::Sec(s, _) => (s, 0),
                    });
                    continue;
                }
                0 => match minus.take() {
                    Some(m) => (K::Diff(m, 1 << len), raw(inplace())),
                    None if len == 3 => (K::Abs, raw(inplace())),
                    _ => no(&f.path, "a short pointer"),
                },
                2 => (K::Branch, raw(0)),
                3 => (K::Page, raw(0)),
                4 => (K::Off, raw(0)),
                5 => (K::GotPage, raw(0)),
                6 => (K::GotOff, raw(0)),
                7 => (K::Got, raw(0)),
                8 => (K::Page, raw(0)),
                9 => (K::TlvOff, raw(0)),
                _ => no(&f.path, &format!("relocation {ty}")),
            };
            f.rels.push((i, at, kind, to, a + std::mem::take(&mut add)));
        }
    }
    for r in &f.rels {
        if r.2 == K::Abs && !f.secs[r.0].as_ref().unwrap().data {
            f.secs[r.0].as_mut().unwrap().data = true;
        }
    }
    f
}
fn text16(b: &'static [u8], at: usize) -> Name {
    std::str::from_utf8(b[at..at + 16].split(|c| *c == 0).next().unwrap()).unwrap_or("?")
}

/// The object files of a static library, by GNU's and BSD's rules for names.
fn members(path: &str) -> Vec<(String, &'static [u8])> {
    let b: &'static [u8] = std::fs::read(path)
        .unwrap_or_else(|e| fail(0, format!("couldn't read `{path}`: {e}")))
        .leak();
    if !b.starts_with(b"!<arch>\n") {
        no(path, "what is no static library");
    }
    let (mut at, mut l) = (8, vec![]);
    while at + 60 <= b.len() {
        let h = &b[at..at + 60];
        let num = |h: &[u8]| {
            std::str::from_utf8(h)
                .ok()
                .and_then(|s| s.trim().parse::<usize>().ok())
                .unwrap_or_else(|| fail(0, format!("`{path}` is damaged")))
        };
        let size = num(&h[48..58]);
        let mut body = b
            .get(at + 60..at + 60 + size)
            .unwrap_or_else(|| fail(0, format!("`{path}` is damaged")));
        at = (at + 60 + size).next_multiple_of(2);
        let mut name = String::from_utf8_lossy(&h[..16]).trim_end().to_string();
        if let Some(n) = name.strip_prefix("#1/") {
            let n = num(n.as_bytes());
            name = String::from_utf8_lossy(&body[..n]).trim_end_matches('\0').into();
            body = &body[n..];
        }
        if matches!(&name[..], "/" | "//" | "/SYM64/") || name.starts_with("__.SYMDEF") || body.len() < 64 {
            continue;
        }
        // Members begin at even places, those of a Mach-O file need more.
        l.push((format!("{path}({})", name.trim_end_matches('/')), body));
    }
    l
}
/// The object files that `Asked` has read, for `Objects::load`.
static READ: std::sync::Mutex<Vec<File>> = std::sync::Mutex::new(vec![]);
fn read(g: &G, l: &[String]) -> Vec<File> {
    let mac = g.target.os == "macos";
    l.iter()
        .flat_map(|p| members(p))
        .filter(|m| !mac || !m.1.starts_with(b"BC"))
        .map(|(p, b)| {
            if b.starts_with(b"\x7fELF") && !mac {
                elf(p, b, g.target.os == "freebsd")
            } else if b.starts_with(&0xFEED_FACFu32.to_le_bytes()) && mac {
                macho(p, b)
            } else {
                no(&p, "an object file of another format")
            }
        })
        .collect()
}
/// What the static libraries ask for of what is in the program: only that has to be there of other crates.
pub struct Asked {
    has: HashMap<Name, usize>,
    taken: Vec<bool>,
    pub names: std::collections::HashSet<Name>,
}
impl Asked {
    pub fn new(g: &G, l: &[String]) -> Asked {
        let files = read(g, l);
        let mut has = HashMap::new();
        for (i, f) in files.iter().enumerate() {
            for s in &f.syms {
                if s.global && !matches!(s.def, Def::None { .. }) {
                    has.entry(s.name).or_insert(i);
                }
            }
        }
        let taken = vec![false; files.len()];
        *READ.lock().unwrap() = files;
        Asked { has, taken, names: Default::default() }
    }
    /// The program imports `n`.
    pub fn add(&mut self, g: &G, n: &str) {
        if crate::elf::of_system(g, n) {
            return;
        }
        let files = READ.lock().unwrap();
        let mut todo: Vec<usize> = self.has.get(n).copied().into_iter().collect();
        while let Some(i) = todo.pop() {
            if std::mem::replace(&mut self.taken[i], true) {
                continue;
            }
            for s in &files[i].syms {
                if let (true, Def::None { weak }) = (s.global, &s.def) {
                    self.names.insert(s.name);
                    if !weak {
                        todo.extend(self.has.get(s.name));
                    }
                }
            }
        }
    }
}
impl Objects {
    /// Takes from the static libraries `l` what `names`, the imports, ask for, and what that asks for; more imports go
    /// to the end of `names`. `known`: is it certain that the system has this name? `most`: what the statics of the
    /// program are aligned to of which each thread has a copy. Those of the libraries come last, and
    /// `link::place_thread_statics` goes on behind them.
    pub fn load(g: &G, l: &[String], names: &mut Vec<&str>, most: usize, known: &dyn Fn(&str) -> bool) -> Objects {
        let mut o = Objects { align: 1, ..Default::default() };
        if l.is_empty() {
            return o;
        }
        let files = std::mem::take(&mut *READ.lock().unwrap());
        let files = if files.is_empty() { read(g, l) } else { files };
        let own: HashMap<String, LinkedBits> = {
            let l: Vec<LinkedBits> = g
                .exports
                .lock()
                .unwrap()
                .iter()
                .filter(|x| x.1 != crate::attr::ALLOCATOR)
                .map(|x| x.0)
                .collect();
            l
        }
        .into_iter()
        .filter(|f| {
            if f.as_static().is_some() {
                g.consts[f.expect_static()].import == 0
            } else {
                g.fns[f.as_fn().unwrap()].body != 0
            }
        })
        .map(|f| (g.exported_name(f).to_string(), f))
        .collect();
        let mut has: HashMap<Name, usize> = HashMap::new();
        for (i, f) in files.iter().enumerate() {
            for s in &f.syms {
                if s.global && !matches!(s.def, Def::None { .. }) {
                    has.entry(s.name).or_insert(i);
                }
            }
        }
        // What is needed, in the order in which that is found.
        let (mut need, mut taken): (Vec<usize>, Vec<bool>) = (vec![], vec![false; files.len()]);
        let mut take = |n: &str, need: &mut Vec<usize>| {
            if !own.contains_key(n) {
                if let Some(&i) = has.get(n) {
                    if !std::mem::replace(&mut taken[i], true) {
                        need.push(i);
                    }
                }
            }
        };
        for n in names.iter() {
            if !crate::elf::of_system(g, n) {
                take(n, &mut need);
            }
        }
        let mut i = 0;
        while i < need.len() {
            for s in &files[need[i]].syms {
                if s.global && matches!(s.def, Def::None { weak: false }) {
                    take(s.name, &mut need);
                }
            }
            i += 1;
        }
        let mut files: Vec<Option<File>> = files.into_iter().map(Some).collect();
        let files: Vec<File> = need.iter().map(|i| files[*i].take().unwrap()).collect();
        // Sections of all files get numbers.
        let first: Vec<usize> = files
            .iter()
            .scan(0, |n, f| {
                let x = *n;
                *n += f.secs.len();
                Some(x)
            })
            .collect();
        let mut defs: HashMap<Name, (Spot, bool)> = HashMap::new();
        let mut commons: Vec<(Name, usize, usize)> = vec![];
        for (f, &n) in files.iter().zip(&first) {
            for s in f.syms.iter().filter(|s| s.global) {
                let loc = match s.def {
                    Def::None { .. } => continue,
                    Def::Common(z, a) => {
                        match commons.iter_mut().find(|c| c.0 == s.name) {
                            Some(c) => (c.1, c.2) = (c.1.max(z), c.2.max(a)),
                            _ => commons.push((s.name, z, a)),
                        }
                        continue;
                    }
                    Def::Sec(x, v) => Spot::Sec(n + x, v),
                    Def::Zero => Spot::Zero,
                };
                if own.contains_key(s.name) {
                    if s.weak {
                        continue;
                    }
                    fail(0, format!("symbol `{}` is defined in the program and in `{}`", s.name, f.path));
                }
                match defs.get(s.name) {
                    Some((_, false)) if !s.weak => {
                        fail(0, format!("symbol `{}` is defined several times, also in `{}`", s.name, f.path))
                    }
                    Some((_, w)) if !*w || s.weak => {}
                    _ => {
                        defs.insert(s.name, (loc, s.weak));
                    }
                }
            }
        }
        let mut secs: Vec<(Option<Sec>, String)> = vec![];
        let mut rels = vec![];
        for (f, &n) in files.into_iter().zip(&first) {
            for s in f.secs {
                secs.push((s, f.path.clone()));
            }
            for (sec, at, kind, to, add) in f.rels {
                let kind = if let K::Diff((s, o), l) = kind {
                    K::Diff((n + s, o), l)
                } else {
                    kind
                };
                let to = match to {
                    Raw::Sec(s, o) => Ok(Spot::Sec(n + s, o)),
                    Raw::Sym(i) => {
                        let s = &f.syms[i];
                        match s.def {
                            Def::Sec(x, v) if !s.global => Ok(Spot::Sec(n + x, v)),
                            Def::Zero if !s.global => Ok(Spot::Zero),
                            Def::None { weak } => Err((s.name, weak)),
                            _ => Err((s.name, false)),
                        }
                    }
                };
                rels.push((n + sec, at, kind, to, add));
            }
        }
        for (n, size, align) in commons {
            if defs.contains_key(n) || own.contains_key(n) {
                continue;
            }
            defs.insert(n, (Spot::Sec(secs.len(), 0), false));
            secs.push((
                Some(Sec { bytes: &[], size, align: align.max(1), data: true, at: 0, calls: None }),
                String::new(),
            ));
        }
        for (s, _) in &mut secs {
            if let Some(s) = s.as_mut().filter(|s| s.calls.is_none()) {
                o.align = o.align.max(s.align);
                let end = if s.data { &mut o.data } else { &mut o.text };
                s.at = align_up(*end, s.align);
                *end = s.at + s.size;
            }
        }
        // The lists of all files one behind the other, as the linker script of a C compiler has it.
        for end in [0, 1, 2, 4, 3] {
            let mut l: Vec<_> = secs
                .iter_mut()
                .filter_map(|s| s.0.as_mut())
                .filter(|s| s.calls.is_some_and(|c| c.0 == end))
                .collect();
            if l.is_empty() {
                continue;
            }
            l.sort_by_key(|s| s.calls);
            let most = l
                .iter()
                .map(|s| s.align)
                .max()
                .unwrap()
                .max(if end == 3 { most } else { 8 })
                .max(8);
            (o.data, o.align) = (align_up(o.data, most), o.align.max(most));
            if end == 3 {
                o.tls = most;
            }
            let from = o.data;
            for s in l {
                s.at = if end == 3 { align_up(o.data, s.align) } else { o.data };
                o.data = s.at + s.size;
            }
            o.calls[end as usize] = (from, o.data - from);
        }
        let place = |n: &str| own.get(n).map(|f| Spot::Own(*f)).or(defs.get(n).map(|d| d.0));
        for (i, n) in names.iter().enumerate() {
            if let Some(x) = place(n) {
                o.local.insert(i, x);
            }
        }
        for (sec, at, kind, to, add) in rels {
            let to = match to {
                Ok(l) if matches!(kind, K::Got | K::GotPage | K::GotOff) => {
                    let i = o.local.iter().find(|x| *x.1 == l).map(|x| *x.0).unwrap_or_else(|| {
                        names.push("");
                        names.len() - 1
                    });
                    o.local.insert(i, l);
                    To::Import(i)
                }
                Ok(l) => To::At(l),
                Err((n, weak)) => {
                    let l = place(n).or((weak && !known(n)).then_some(Spot::Zero));
                    match l {
                        Some(l) if !matches!(kind, K::Got | K::GotPage | K::GotOff) => To::At(l),
                        _ => {
                            let i = names.iter().position(|x| *x == n).unwrap_or_else(|| {
                                names.push(n);
                                names.len() - 1
                            });
                            if let Some(l) = l {
                                o.local.insert(i, l);
                            }
                            To::Import(i)
                        }
                    }
                }
            };
            if let To::At(Spot::Sec(s, _)) = to {
                if secs[s].0.is_none() {
                    no(&secs[sec].1, "a reference to a section that is left out");
                }
            }
            let local = |k: u8| {
                matches!(to, To::At(Spot::Sec(s, _))
                if matches!(secs[s].0.as_ref().unwrap().calls, Some((c, _)) if c == k))
            };
            if kind == K::TlvOff && !local(4) {
                no(&secs[sec].1, "thread-local data of another library");
            }
            let kind = if kind == K::Abs && local(3) { K::TlvAt } else { kind };
            o.rels.push(Rel { sec, at, kind, to, add });
        }
        o.secs = secs
            .into_iter()
            .map(|s| {
                s.0.unwrap_or(Sec { bytes: &[], size: 0, align: 1, data: false, at: 0, calls: None })
            })
            .collect();
        o
    }
    /// Offset in the image of a place in section `s`.
    pub fn at(&self, s: usize, off: i64) -> i64 {
        let x = &self.secs[s];
        (if x.data { self.db } else { self.tb } + x.at) as i64 + off
    }
    /// How far the thread-local variable whose first value is at `at` in the image is from the thread pointer.
    fn tp(&self, at: i64) -> i64 {
        let (from, size) = self.calls[3];
        at - (self.db + from + align_up(size, self.tls)) as i64
    }
    /// Copies the sections into the image and applies all relocations but `Abs`, which are for the loader. `sym`:
    /// address of a symbol, `got`: of the pointer to it.
    pub fn put(
        &self,
        img: *mut u8,
        own: &dyn Fn(LinkedBits) -> i64,
        stub: &dyn Fn(usize) -> i64,
        got: &dyn Fn(usize) -> i64,
    ) {
        for (i, s) in self.secs.iter().enumerate() {
            if s.size != 0 {
                unsafe {
                    let p = img.add(self.at(i, 0) as usize);
                    std::ptr::copy_nonoverlapping(s.bytes.as_ptr(), p, s.bytes.len());
                    std::ptr::write_bytes(p.add(s.bytes.len()), 0, s.size - s.bytes.len());
                }
            }
        }
        for r in &self.rels {
            let p = self.at(r.sec, r.at as i64);
            let s = match r.to {
                To::At(Spot::Sec(s, o)) => self.at(s, o),
                To::At(Spot::Own(f)) => own(f),
                To::At(Spot::Zero) => 0,
                To::Import(i) => stub(i),
            };
            let g = || {
                if let To::Import(i) = r.to {
                    got(i)
                } else {
                    unreachable!()
                }
            };
            let q = unsafe { img.add(p as usize) };
            let w = |n: usize, v: i64| {
                if n == 4 && v != v as i32 as i64 {
                    fail(0, "program too large");
                }
                unsafe { std::ptr::copy_nonoverlapping(v.to_le_bytes().as_ptr(), q, n) }
            };
            let ins = || unsafe { (q as *const u32).read_unaligned() };
            let page = |t: i64| {
                let d = ((t >> 12) - (p >> 12)) as u32;
                w(4, (ins() & 0x9f00_001f | (d & 3) << 29 | (d >> 2 & 0x7ffff) << 5) as i32 as i64);
            };
            let low = |t: i64| {
                let i = ins();
                let sh = if i & 0x3b00_0000 == 0x3900_0000 {
                    if i & 0x0480_0000 == 0x0480_0000 {
                        4
                    } else {
                        i >> 30
                    }
                } else {
                    0
                };
                w(4, (i & !(0xfff << 10) | (t as u32 & 0xfff) >> sh << 10) as i32 as i64);
            };
            match r.kind {
                K::Abs => {}
                K::Rel => w(4, s + r.add - p),
                K::Rel8 => w(8, s + r.add - p),
                K::Got => w(4, g() + r.add - p),
                K::Branch => {
                    let d = (s + r.add - p) / 4;
                    w(4, (ins() & 0xfc00_0000 | d as u32 & 0x3ff_ffff) as i32 as i64);
                }
                K::Page => page(s + r.add),
                K::Off => low(s + r.add),
                K::GotPage => page(g()),
                K::GotOff => low(g()),
                // ldr x0, [x0, x]: add x0, x0, x
                K::TlvOff => w(4, (0x9100_0000 | ins() & 0x3ff | ((s + r.add) as u32 & 0xfff) << 10) as i32 as i64),
                K::TlvAt => w(8, s + r.add - (self.db + self.calls[3].0) as i64),
                _ if !matches!(r.to, To::At(Spot::Sec(s, _)) if matches!(self.secs[s].calls, Some((3, _))))
                    && r.kind != K::TpStart =>
                {
                    fail(0, "unsupported: thread-local data of another library in a C library")
                }
                K::Tp => w(4, self.tp(s) + r.add),
                // mov reg, [x] or add reg, [x], to one with the number itself.
                K::TpLoad => {
                    let b = unsafe { std::slice::from_raw_parts_mut(q.sub(3), 3) };
                    let op = match b[1] {
                        0x8b => 0xc7,
                        0x03 => 0x81,
                        _ => fail(0, "unsupported: an access to thread-local data in a C library"),
                    };
                    (b[0], b[1], b[2]) = (0x48 | b[0] >> 2 & 1, op, 0xc0 | b[2] >> 3 & 7);
                    w(4, self.tp(s) + r.add + 4);
                }
                // mov rax, fs:0; lea rax, [rax + x]: in place of `data16 lea rdi, [..]` and a call with prefixes
                K::TpCall => unsafe {
                    std::ptr::copy_nonoverlapping(
                        [0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0, 0x48, 0x8d, 0x80].as_ptr(),
                        q.sub(4),
                        12,
                    );
                    (q.add(8) as *mut u32).write_unaligned((self.tp(s) + r.add + 4) as u32);
                },
                // The same alone, for `lea rdi, [..]` and a call of 5 or 6 bytes
                K::TpStart => unsafe {
                    let long = *q.add(4) == 0xff;
                    let code = [0x66, 0x66, 0x66, 0x66, 0x64, 0x48, 0x8b, 0x04, 0x25, 0, 0, 0, 0];
                    std::ptr::copy_nonoverlapping(code.as_ptr().add(!long as usize), q.sub(3), 12 + long as usize);
                },
                K::Diff((s0, o0), n) => w(n as usize, s + r.add - self.at(s0, o0)),
            }
        }
    }
}
