//! What the writers of all file formats share: which code and data get into the program, and in which order.
use crate::{attr::OWN, cg::*, glob::*, uncalled::UNMADE, util::*};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// A run of consecutive functions compiled by one worker. Offsets are in bytes of its code.
#[derive(Clone, Copy, Default)]
pub struct Batch {
    pub worker: u32,
    pub start: u32,
    pub end: u32,
    pub r0: u32,
    pub r1: u32,
    /// Its frames in `Unw::frs`.
    pub u0: u32,
    pub u1: u32,
    /// Of `Sites`.
    pub p0: u32,
    pub p1: u32,
    pub f0: u32,
    pub f1: u32,
    /// See `Nudge::need`.
    pub fit: [u32; 2],
}
pub fn a(x: usize, n: usize) -> usize {
    (x + n - 1) & !(n - 1)
}
/// In place of the batch in `fnpos`: the code is that of an instance, whose number is in place of the offset.
pub const LATE: u32 = u32::MAX;
/// Raw image pointer shared by the parallel copy/patch/hash passes (disjoint ranges).
pub struct Img(pub *mut u8);
unsafe impl Sync for Img {}

/// Kinds of libraries.
pub const LIB: u64 = 0;
pub const FRAMEWORK: u64 = 1;
pub const STATIC: u64 = 2;
/// A static one, by its file.
pub const ARCHIVE: u64 = 3;
pub fn kind(s: &str) -> Option<u64> {
    match s {
        "dylib" => Some(LIB),
        "framework" => Some(FRAMEWORK),
        "static" => Some(STATIC),
        _ => None,
    }
}
/// What the attributes and the command line of this crate say, in the order of the source, each once.
pub fn own_libs(g: &G) -> Vec<(String, u64)> {
    let mut l = g.libs.lock().unwrap().clone();
    l.sort();
    let mut o = g.crates.last().unwrap().libs.clone();
    for (_, n, k) in l {
        if !o.contains(&(n.clone(), k)) {
            o.push((n, k));
        }
    }
    o
}
/// The names by which the loader finds the dynamic libraries of the program, without those of C, which are there
/// anyway, and the files of the static ones. `soname`: what a file says that its name is, or `None` if it is no
/// library.
pub fn natives(g: &G, soname: &dyn Fn(&[u8]) -> Option<String>) -> (Vec<String>, Vec<String>) {
    let mut l: Vec<(String, u64)> = vec![];
    for x in g
        .crates
        .iter()
        .rev()
        .skip(1)
        .flat_map(|c| c.libs.iter().cloned())
        .chain(own_libs(g))
    {
        if !l.contains(&x) {
            l.push(x);
        }
    }
    let (mut out, mut stat) = (vec![], vec![]);
    if l.is_empty() {
        return (out, stat);
    }
    let mac = g.target.os == "macos";
    let dirs = crate::image::DIRS.lock().unwrap().clone();
    // Where the system has its own: known on a Mac, where they are no files; else only to be found if this is such a
    // system.
    let system: &[&str] = if mac || g.target.name != crate::target::host().name {
        &[]
    } else {
        &[
            "/lib/x86_64-linux-gnu",
            "/usr/lib/x86_64-linux-gnu",
            "/lib64",
            "/usr/lib64",
            "/lib",
            "/usr/lib",
            "/usr/local/lib",
        ]
    };
    let own = |file: &str| {
        dirs.iter()
            .map(|d| &d[..])
            .chain(system.iter().copied())
            .map(|d| format!("{d}/{file}"))
            .find(|p| std::path::Path::new(p).is_file())
    };
    let find = |file: &str| own(file).or_else(|| if system.is_empty() { None } else { of_gcc(file) });
    for (n, k) in l {
        if k == ARCHIVE {
            if std::path::Path::new(&n).is_file() {
                stat.push(n);
                continue;
            }
            fail(0, format!("cannot find the library `{n}`"));
        }
        if g.target.os == "freebsd" && k == LIB {
            if let Some(x) = crate::elf::BSD.iter().find(|x| x.0 == n) {
                out.push(x.1.into());
                continue;
            }
        }
        if k != FRAMEWORK && matches!(&n[..], "c" | "m" | "pthread" | "dl" | "rt" | "util" | "System") {
            continue;
        }
        // What gets a panic up the stack. For linkers there is only a script somewhere, the loader knows it by this
        // name.
        if !mac && k == LIB && n == "gcc_s" {
            out.push("libgcc_s.so.1".into());
            continue;
        }
        if k == FRAMEWORK && !mac {
            fail(0, "link kind `framework` is only supported on Apple targets");
        }
        let file = if k == FRAMEWORK {
            format!("{n}.framework/{n}")
        } else if mac {
            format!("lib{n}.dylib")
        } else {
            format!("lib{n}.so")
        };
        let ar = || find(&format!("lib{n}.a"));
        if k == STATIC {
            stat.push(ar().unwrap_or_else(|| no_static(&n)));
            continue;
        }
        // As a linker, takes a static one if there is no other.
        let path = find(&file);
        if path.is_none() {
            if let Some(p) = ar() {
                stat.push(p);
                continue;
            }
        }
        let found = path.map(|p| {
            std::fs::read(&p)
                .ok()
                .and_then(|f| soname(&f))
                .unwrap_or_else(|| fail(0, format!("unsupported: `{p}` is no library for this target")))
        });
        let s = found.unwrap_or_else(|| {
            if !mac {
                fail(0, format!("cannot find the library `{n}`: `{file}` is not in a directory given by `-L`"))
            } else if k == FRAMEWORK {
                format!("/System/Library/Frameworks/{file}")
            } else {
                format!("/usr/lib/{file}")
            }
        });
        #[cfg(target_os = "macos")]
        if mac && s.starts_with('/') {
            extern "C" {
                fn dlopen_preflight(p: *const std::ffi::c_char) -> bool;
            }
            let c = std::ffi::CString::new(&s[..]).unwrap_or_default();
            if !unsafe { dlopen_preflight(c.as_ptr()) } {
                fail(0, format!("cannot find the library `{n}`: neither in a directory given by `-L`, nor as `{s}`"));
            }
        }
        let s = if s.is_empty() { file } else { s };
        if !out.contains(&s) {
            out.push(s);
        }
    }
    (out, stat)
}
/// The file `file` in the directory of the newest gcc: what C++ needs is there.
#[cold]
fn of_gcc(file: &str) -> Option<String> {
    let l = std::fs::read_dir("/usr/lib/gcc/x86_64-linux-gnu").ok()?;
    let version = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split('.').next()?.parse().ok())
            .unwrap_or(0u32)
    };
    l.flatten()
        .map(|e| e.path())
        .filter(|p| p.join(file).is_file())
        .max_by_key(|p| version(p))
        .map(|p| p.join(file).to_string_lossy().into_owned())
}
fn no_static(n: &str) -> ! {
    fail(
        0,
        format!(
            "could not find native static library `{n}`, perhaps an -L flag is missing? There is no `lib{n}.a` in \
            the directories that it gives"
        ),
    )
}
/// The static libraries of a library must be there when it is made, though only a program needs them.
pub fn statics(g: &G) {
    for (n, k) in own_libs(g) {
        if k == STATIC
            && !crate::image::DIRS
                .lock()
                .unwrap()
                .iter()
                .any(|d| std::path::Path::new(&format!("{d}/lib{n}.a")).is_file())
        {
            no_static(&n);
        }
    }
}
/// Where fn or static `f` of ours is that a C library asks for.
pub fn owned(g: &G, f: u32, fnpos: &VArr<(u32, u32)>, code: &dyn Fn(u32) -> usize, oaddr: &[u64]) -> i64 {
    let at = if f & OWN != 0 {
        {
            let at = oaddr[g.consts[(f & !OWN) as usize].obj as usize];
            number(at).unwrap_or(at) as usize
        }
    } else if f < g.base.fns && fnpos[f as usize].0 != LATE {
        0
    } else {
        code(f)
    };
    if at == 0 {
        fail(
            0,
            format!("unsupported: a C library uses `{}` of another crate, which nothing else does", g.exported_name(f)),
        );
    }
    at as i64
}
/// The fns from `extern` blocks: those of this crate that `o` refers to, or `all`, in the order of their declaration,
/// those of other crates that `o` refers to in the order of the references.
pub fn externs(g: &G, o: &Order, all: bool) -> Vec<u32> {
    let mut l: Vec<u32> = (g.base.fns..g.fns.len() as u32)
        .filter(|&f_| {
            let f = &g.fns[f_ as usize];
            f.body == 0 && f.tr == 0 && f.import & OWN == 0 && (all || o.ext.used[f_ as usize - o.ext.lo])
        })
        .collect();
    l.extend(&o.ext.far);
    l
}
/// The names of the imported fns, noted in `Func::import`, and the number of `exit`.
pub fn imports<'g>(g: &'g G, ext: &[u32]) -> (Vec<&'g str>, usize) {
    let mut names = vec![];
    for &i in ext {
        let n = g.link_name(&g.fns[i as usize]);
        let j = names.iter().position(|x| *x == n).unwrap_or_else(|| {
            names.push(n);
            names.len() - 1
        });
        g.fns.at(i as usize).import = j as u32;
    }
    let exit = names.iter().position(|x| *x == "exit").unwrap_or_else(|| {
        names.push("exit");
        names.len() - 1
    });
    (names, exit)
}
/// The import that ends the program when nobody catches a panic; it gets 101.
pub fn ending<'g>(g: &'g G, names: &mut Vec<&'g str>, exit: usize) -> usize {
    if !g.aborts {
        return exit;
    }
    names.iter().position(|x| *x == "abort").unwrap_or_else(|| {
        names.push("abort");
        names.len() - 1
    })
}
/// Code that a program has if it can panic, and the table behind it. See `Table`.
pub struct Panics {
    pub t: crate::places::Table,
    /// The numbers of `write` and `abort`.
    pub write: usize,
    pub abort: usize,
    pub report: u32,
}
impl Panics {
    pub fn new<C: Gen>(g: &G, cgs: &[C], o: &Order, names: &mut Vec<&str>) -> Option<Panics> {
        if o.report == NONE {
            return None;
        }
        let t = crate::places::Table::new(g, cgs, &o.all)?;
        let mut import = |n| {
            names.iter().position(|x| *x == n).unwrap_or_else(|| {
                names.push(n);
                names.len() - 1
            })
        };
        Some(Panics { t, write: import("write"), abort: import("abort"), report: o.report })
    }
    /// How much room it needs with `code` bytes of code.
    pub fn size(&self, code: usize) -> usize {
        (code + self.t.b.len()).next_multiple_of(16)
    }
}
/// The slots of statics from `extern` blocks that code or data refer to, as (object, import), in the order of the
/// references. Puts the names among the imports.
#[inline]
pub fn cells<'g, C: Gen>(g: &'g G, cgs: &[C], o: &Order, names: &mut Vec<&'g str>) -> Vec<(usize, usize)> {
    let l = g.cells.lock().unwrap();
    if l.is_empty() {
        return vec![];
    }
    let m: crate::HashMap<u32, u32, Bh> = l.iter().copied().collect();
    let mut out: Vec<(usize, usize)> = vec![];
    let mut add = |ob: u32| {
        let Some(&c) = m.get(&ob) else { return };
        if out.iter().any(|x| x.0 == ob as usize) {
            return;
        }
        let n = g.link_name_of(&g.consts[c as usize]);
        out.push((
            ob as usize,
            names.iter().position(|x| *x == n).unwrap_or_else(|| {
                names.push(n);
                names.len() - 1
            }),
        ));
    };
    for b in &o.all {
        for r in &cgs[b.worker as usize].relocs()[b.r0 as usize..b.r1 as usize] {
            if r.target >> 30 == 1 {
                add(r.target & 0x3fff_ffff);
            }
        }
    }
    for i in (g.base.objs as usize..*g.nstr1 as usize).chain(o.lits.iter().copied()) {
        for r in &g.ob(i).relocs {
            add(r.1);
        }
    }
    out
}
/// The imports that a program can do without: all but the first `n` that only `cells` for `G::weaks` are for.
pub fn weak(g: &G, cells: &[(usize, usize)], n: usize) -> Vec<usize> {
    let l = g.cells.lock().unwrap();
    let is = |o: usize| l.iter().any(|x| x.0 as usize == o && g.consts[x.1 as usize].val != 0);
    cells
        .iter()
        .filter(|c| c.1 >= n && cells.iter().all(|x| x.1 != c.1 || is(x.0)))
        .map(|c| c.1)
        .collect()
}
/// Names that are in every libc, so that nobody need look for whether they are used.
const LIBC: [&str; 75] = [
    "__cxa_atexit",
    "__errno_location",
    "__error",
    "_exit",
    "abort",
    "abs",
    "atoi",
    "bsearch",
    "calloc",
    "clock",
    "clock_gettime",
    "close",
    "dlopen",
    "dlsym",
    "dup",
    "dup2",
    "execve",
    "exit",
    "fclose",
    "fflush",
    "fgets",
    "fopen",
    "fork",
    "fprintf",
    "fputc",
    "fputs",
    "fread",
    "free",
    "fwrite",
    "getchar",
    "getenv",
    "getpid",
    "gettimeofday",
    "isatty",
    "kill",
    "labs",
    "lseek",
    "malloc",
    "memchr",
    "memcmp",
    "memcpy",
    "memmove",
    "memset",
    "mmap",
    "munmap",
    "nanosleep",
    "open",
    "perror",
    "pipe",
    "posix_memalign",
    "pthread_create",
    "pthread_join",
    "putchar",
    "puts",
    "qsort",
    "rand",
    "read",
    "realloc",
    "sbrk",
    "signal",
    "sleep",
    "snprintf",
    "sprintf",
    "srand",
    "strcmp",
    "strcpy",
    "strlen",
    "strncmp",
    "strtol",
    "time",
    "unlink",
    "usleep",
    "waitpid",
    "write",
    "printf",
];
/// Those of the imported fns `ext` and slots `cells` that something refers to that `main` gets to. A program does not
/// start if an import does not exist, and to a linker that throws away what nothing uses the others would not matter.
/// The search ends when all are found: mostly at once.
#[allow(clippy::too_many_arguments)]
pub fn live<C: Gen>(g: &G, cgs: &[C], o: &Order, fnpos: &VArr<(u32, u32)>, fnobjs: &[(u32, u32)], ext: &mut Vec<u32>) {
    use std::collections::{HashMap, HashSet};
    // Nor for what need not be there (`name@`), nor for the unwinder's on a Mac, which are in the library that has all
    // of `LIBC`.
    let sure = |n: &str| LIBC.contains(&n) || n.ends_with('@') || g.target.os == "macos" && n.starts_with("_Unwind_");
    // What std declares is there wherever it runs, the real one's and ours.
    let std = |m: u32| g.in_lib(m);
    if g.cells
        .lock()
        .unwrap()
        .iter()
        .map(|x| &g.consts[x.1 as usize])
        .all(|c| std(c.module) || sure(g.link_name_of(c)))
        && ext
            .iter()
            .map(|&f| &g.fns[f as usize])
            .all(|f| std(f.module) || sure(g.link_name(f)))
    {
        return;
    }
    let cells: HashMap<u32, u32, Bh> = g.cells.lock().unwrap().iter().copied().collect();
    let mut left: HashSet<u32, Bh> = ext.iter().copied().chain(cells.keys().map(|c| 1 << 30 | c)).collect();
    let mut todo = g.roots();
    todo.extend(&o.helps);
    for (on, l) in PARTS {
        if if on { o.unw } else { o.full } {
            todo.extend(
                l.iter()
                    .map(|&i| g.uws[i].load(Relaxed))
                    .filter(|&x| x != NONE)
                    .map(|x| RINST | x),
            );
        }
    }
    visit(g, cgs, o, fnpos, fnobjs, todo, &mut |t| {
        if t & RINST != 0 && t >> 30 == 0 {
            return (false, true);
        }
        let cell = t >> 30 == 1 && cells.contains_key(&(t & 0x3fff_ffff));
        if t >> 30 == 1 && !cell {
            return (false, true);
        }
        left.remove(&t);
        (left.is_empty(), !cell)
    });
    // Code that never runs calls whatever comes first.
    ext.retain(|&f| {
        let l = left.contains(&f);
        if l {
            g.fns.at(f as usize).import = 0;
        }
        !l
    });
    g.cells.lock().unwrap().retain(|c| !left.contains(&(1 << 30 | c.0)));
}
/// The first of the instances and fns in `want` that `main`, a static or an exported fn gets to.
#[cold]
pub fn needed<C: Gen>(g: &G, cgs: &[C], o: &Order, fnpos: &VArr<(u32, u32)>, want: &[u32]) -> Option<u32> {
    let mut todo = g.roots();
    todo.extend(
        (g.base.consts as usize..g.consts.len())
            .map(|i| &g.consts[i])
            .filter(|k| k.kind != 0 && k.obj != 0)
            .map(|k| 1 << 30 | k.obj),
    );
    let mut found = None;
    visit(g, cgs, o, fnpos, &o.fnobjs, todo, &mut |t| {
        if t >> 30 == 0 && want.contains(&t) {
            found = Some(t);
        }
        (found.is_some(), true)
    });
    found
}
/// Goes through all that is reached from `todo`, as relocations name it. `see` gets each object, instance and fn
/// without a body; it says whether that is enough, and whether an object that stands for code counts as that.
fn visit<C: Gen>(
    g: &G,
    cgs: &[C],
    o: &Order,
    fnpos: &VArr<(u32, u32)>,
    fnobjs: &[(u32, u32)],
    mut todo: Vec<u32>,
    see: &mut dyn FnMut(u32) -> (bool, bool),
) {
    let code: crate::HashMap<u32, u32, Bh> = fnobjs.iter().copied().collect();
    let (mut fns, mut insts, mut objs) =
        (vec![false; g.fns.len()], vec![false; o.ipos.len()], vec![false; g.objs.len()]);
    while let Some(t) = todo.pop() {
        let x = t & 0x3fff_ffff;
        match t >> 30 {
            1 => {
                if std::mem::replace(&mut objs[x as usize], true) {
                    continue;
                }
                let (end, more) = see(t);
                if end {
                    return;
                }
                if let Some(c) = code.get(&x).filter(|_| more) {
                    todo.push(*c);
                }
                todo.extend(g.ob(x as usize).relocs.iter().map(|r| 1 << 30 | r.1));
            }
            2 => {}
            _ => {
                let (b, from, to) = if x & RINST != 0 {
                    let i = (x & (RINST - 1)) as usize;
                    if std::mem::replace(&mut insts[i], true) {
                        continue;
                    }
                    if see(x).0 {
                        return;
                    }
                    let b = &o.all[o.ipos[i] as usize];
                    (b, 0, u32::MAX)
                } else {
                    if std::mem::replace(&mut fns[x as usize], true) {
                        continue;
                    }
                    let f = &g.fns[x as usize];
                    if f.body == 0 {
                        if f.import & OWN != 0 {
                            todo.push(f.import & !OWN);
                        } else if see(x).0 {
                            return;
                        }
                        continue;
                    }
                    if see(x).0 {
                        return;
                    }
                    let (b, from) = fnpos[x as usize];
                    if b == LATE {
                        todo.push(RINST | from);
                        continue;
                    }
                    let b = &o.all[b as usize];
                    // Up to the next one.
                    (
                        b,
                        from,
                        (x + 1..b.f1)
                            .find(|&f| {
                                let x = &g.fns[f as usize];
                                x.body != 0 && x.np == 0 && fnpos[f as usize].0 != LATE
                            })
                            .map_or(u32::MAX, |f| fnpos[f as usize].1),
                    )
                };
                let l = &cgs[b.worker as usize].relocs()[b.r0 as usize..b.r1 as usize];
                let l = &l[l.partition_point(|r| r.at < from)..];
                todo.extend(l.iter().take_while(|r| r.at < to).map(|r| r.target));
                if o.unw {
                    todo.extend(cgs[b.worker as usize].unw().refs_in(from.max(b.start), to.min(b.end)));
                }
            }
        }
    }
}
/// Which of `G::uws` a program has if `Order::unw` (true) or `full`.
const PARTS: [(bool, &[usize]); 2] = [(false, &[0, 3]), (true, &[1, 2])];
/// `all`: the batches and after them the instances that are reachable; `ipos`: the place of each instance there;
/// `lits`: the objects made for bodies that are reachable.
pub struct Order {
    /// Objects that stand for code, and it: those of the program, and those of the image that something refers to.
    pub fnobjs: Vec<(u32, u32)>,
    pub all: Vec<Batch>,
    pub lits: Vec<usize>,
    pub ipos: Vec<u32>,
    ext: Ext,
    /// On wasm: fns of an image that code names as themselves, see `Walk::far`.
    pub fars: Vec<u32>,
    /// There too: what the linker calls, or what code calls by its number.
    pub helps: Vec<u32>,
    /// `routines::REPORT`, if anything panics.
    pub report: u32,
    /// Has the program tables for the unwinder? Only if there is anything to do when something panics.

    /// Only the tables with which the stack can be walked.
    pub walk: bool,
    pub unw: bool,
    /// Does it call `intrinsics_::attempt`?
    pub tries: bool,
    /// Do panics go to the core, for the hook and what is caught? Else the program ends without a word.
    pub full: bool,
}
/// Which fns from `lo` on are referred to; the imported ones are among them. `far`: the imported ones of other crates,
/// in the order of the references: core has some, for `println!`.
struct Ext {
    lo: usize,
    used: Vec<bool>,
    far: Vec<u32>,
}
impl Ext {
    fn new(g: &G) -> Self {
        let is = |i: &usize| g.fns[*i].body == 0 && g.fns[*i].tr == 0;
        let lo = (g.base.fns as usize..g.fns.len()).find(is).unwrap_or(g.fns.len());
        Ext {
            lo,
            used: vec![false; (lo..g.fns.len()).rev().find(is).map_or(0, |hi| hi + 1 - lo)],
            far: vec![],
        }
    }
    #[inline]
    fn note(&mut self, g: &G, t: u32) {
        if t < g.base.fns {
            let f = &g.fns[t as usize];
            if f.body == 0 && f.tr == 0 && !self.far.contains(&t) {
                self.far.push(t);
            }
        } else if let Some(x) = self.used.get_mut((t as usize).wrapping_sub(self.lo)) {
            *x = true;
        }
    }
}
/// Generic instances and string literals were numbered in whatever order the workers met them.
/// Walks references breadth-first from the ordinary functions: that order is reproducible.
/// `miss`: instances of an image that are to be compiled here, see `pre::ALL`: then the result is of no use.
pub fn order<C: Gen>(
    g: &G,
    cgs: &[C],
    batches: &[Batch],
    fnpos: &VArr<(u32, u32)>,
    insts: *const Batch,
    miss: &mut Vec<u32>,
) -> Order {
    let (lit, base) = (*g.nstr1 as usize, g.base.objs as usize);
    let fnobjs = g.fnobjs.lock().unwrap().0.clone();
    let own = fnobjs.len();
    let mut w = Walk {
        g,
        fnpos,
        insts,
        miss,
        base,
        n: 0,
        code: fnobjs.iter().copied().collect(),
        seen: vec![false; g.objs.len()],
        o: Order {
            fnobjs,
            all: batches.to_vec(),
            lits: vec![],
            ipos: vec![u32::MAX; g.insts.len()],
            ext: Ext::new(g),
            fars: vec![],
            helps: vec![],
            report: NONE,
            unw: false,
            walk: false,
            tries: false,
            full: false,
        },
    };
    let mut lates = g.lates.lock().unwrap().clone();
    lates.sort_unstable();
    // Those of other crates only when a static library asks for them.
    let mut far = if *g.has_static { g.far_exports() } else { vec![] };
    for f in lates {
        if fnpos[f as usize].1 != UNMADE && !far.contains(&f) {
            w.add(RINST | fnpos[f as usize].1);
        }
    }
    // Code that the values of constants point to.
    for i in 0..own {
        let x = w.o.fnobjs[i];
        if (x.0 as usize) < lit {
            w.add(x.1);
        }
    }
    for s in sections(g) {
        for c in s.members {
            reach(g, g.consts[c as usize].obj as usize, lit, &mut w.seen, &mut w.o.lits);
        }
        w.found();
    }
    if base > 1 {
        for o in base..lit {
            for r in &g.ob(o).relocs {
                if (r.1 as usize) < base {
                    reach(g, r.1 as usize, lit, &mut w.seen, &mut w.o.lits);
                }
            }
        }
        w.found();
    }
    let wasm = g.target.arch == crate::target::Arch::Wasm32;
    let mut helped = 0u32;
    if wasm {
        let l = crate::wasmlink::roots(g, None);
        w.helped(l);
    }
    let mut uws = 0;
    let mut i = 0;
    let mut asked = None;
    loop {
        if i == w.o.all.len() {
            if far.is_empty() {
                break;
            }
            let asked =
                asked.get_or_insert_with(|| crate::objs::Asked::new(g, &natives(g, &|_| Some(String::new())).1));
            for f in externs(g, &w.o, false) {
                asked.add(g, g.link_name(&g.fns[f as usize]));
            }
            for (_, c) in g.cells.lock().unwrap().iter() {
                asked.add(g, g.link_name_of(&g.consts[*c as usize]));
            }
            let (now, later) = far.into_iter().partition(|f| asked.names.contains(g.exported_name(*f)));
            far = later;
            for f in now {
                if f & OWN == 0 {
                    w.add(RINST | fnpos[f as usize].1);
                } else {
                    reach(g, g.consts[(f & !OWN) as usize].obj as usize, lit, &mut w.seen, &mut w.o.lits);
                    w.found();
                }
            }
            if i == w.o.all.len() {
                break;
            }
        }
        let b = w.o.all[i];
        i += 1;
        if g.unwind {
            let u = cgs[b.worker as usize].unw();
            w.o.unw |= u.any(&b);
            for t in u.refs(&b) {
                w.add(t);
            }
        }
        for r in &cgs[b.worker as usize].relocs()[b.r0 as usize..b.r1 as usize] {
            if r.target >> 30 == 1 {
                let o = (r.target & 0x3fff_ffff) as usize;
                if (o >= lit || o < base) && !w.seen[o] {
                    reach(g, o, lit, &mut w.seen, &mut w.o.lits);
                    w.found();
                }
            } else if r.target >> 30 != 2 {
                w.add(r.target);
            } else if wasm {
                let k = r.target & !RPANIC;
                if k < 32 && helped >> k & 1 == 0 {
                    helped |= 1 << k;
                    let l = crate::wasmlink::roots(g, Some(k as usize));
                    w.helped(l);
                }
            } else if g.unwinds && r.target == RPANIC | 2 {
                w.o.tries = true;
                w.o.unw |= g.unwind;
            } else if w.o.report == NONE {
                let r = g.report.load(Relaxed);
                if r != NONE {
                    w.o.report = RINST | r;
                    w.add(RINST | r);
                    w.o.full = true;
                }
            }
        }
        w.o.full |= w.o.unw;
        for (on, l) in PARTS {
            if if on { w.o.unw } else { w.o.full } {
                for &i in l {
                    let x = g.uws[i].load(Relaxed);
                    if uws >> i & 1 == 0 && x != NONE {
                        uws |= 1 << i;
                        w.add(RINST | x);
                    }
                }
            }
        }
    }
    // Panics that end the program say how they came about too.
    w.o.walk = w.o.full && g.unwinds && !g.unwind && g.loud;
    w.o
}
/// For `--map` and tools/sizes.py: what is in the program, how large and what refers to what. A line is `c` for code or
/// `o` for data, its number, size, name, and behind a tab numbers of the same kind. The first `own` pieces of code are
/// those of the program.
#[cold]
pub fn show_all<C: Gen>(g: &G, cgs: &[C], o: &Order, fnpos: &VArr<(u32, u32)>, own: usize) {
    let mut names = vec![String::from("the program"); o.all.len()];
    for (i, k) in o.ipos.iter().enumerate().filter(|x| *x.1 != u32::MAX) {
        let x = &g.insts[i];
        names[*k as usize] = if x.f & CLOF != 0 {
            let t = g.clos[(x.f & !CLOF) as usize].tok;
            format!("{{closure}} {}:{}", g.cut(t).map_or("", |c| c.file.path), g.place(t).0)
        } else if x.f < NBF {
            format!("made here {}<{}>", x.f, g.tyname(x.args))
        } else {
            g.fn_path(x.f, &g.tuple_of(x.args))
        };
    }
    let code: crate::HashMap<u32, u32> = o.fnobjs.iter().copied().collect();
    // Batches of the program are one behind the other, so that is where its fns are.
    let fun = |t: u32| {
        let (t, mut x) = (t, t & (RINST - 1));
        if t & RINST == 0 {
            if g.fns[x as usize].body == 0 {
                if g.fns[x as usize].import & OWN == 0 {
                    return String::new();
                }
                x = g.fns[x as usize].import & !OWN;
            }
            match fnpos[x as usize] {
                (LATE, i) => x = i,
                (b, _) => return format!(" c{b}"),
            }
        }
        format!(" c{}", o.ipos[x as usize])
    };
    let to = |t: u32| match t >> 30 {
        1 => format!(" o{}", t & 0x3fff_ffff),
        2 => crate::wasmlink::roots(g, Some((t & !RPANIC) as usize))
            .into_iter()
            .map(fun)
            .collect(),
        _ => fun(t),
    };
    for (i, b) in o.all.iter().enumerate() {
        let c = &cgs[b.worker as usize];
        let refs: String = c.relocs()[b.r0 as usize..b.r1 as usize]
            .iter()
            .map(|r| to(r.target))
            .chain(c.unw().refs(b).filter(|_| o.unw).map(&to))
            .collect();
        println!(
            "c{i} {} {}\t{}{refs}",
            b.end - b.start,
            names[i].replace(['\n', '\t'], " "),
            if i == 0 {
                (1..own).map(|i| format!(" c{i}")).collect()
            } else {
                String::new()
            }
        );
    }
    for &i in (g.base.objs as usize..*g.nstr1 as usize)
        .collect::<Vec<_>>()
        .iter()
        .chain(&o.lits)
    {
        let x = g.ob(i);
        let refs: String = x
            .relocs
            .iter()
            .map(|r| format!(" o{}", r.1))
            .chain(code.get(&(i as u32)).map(|t| to(*t)))
            .collect();
        let name = if x.own != NONE {
            g.name(g.consts[x.own as usize].name).to_string()
        } else {
            x.bytes
                .iter()
                .take(40)
                .map(|b| if (32..127).contains(b) { *b as char } else { '.' })
                .collect()
        };
        println!("o{i} {} {name}\t{refs}", x.bytes.len());
    }
}
struct Walk<'g> {
    g: &'g G,
    fnpos: &'g VArr<(u32, u32)>,
    insts: *const Batch,
    miss: &'g mut Vec<u32>,
    /// Objects below it are of an image.
    base: usize,
    /// So many of `lits` are done.
    n: usize,
    code: crate::HashMap<u32, u32, Bh>,
    seen: Vec<bool>,
    o: Order,
}
impl Walk<'_> {
    fn helped(&mut self, l: Vec<u32>) {
        for f in l {
            self.add(f);
            self.o.helps.push(f);
        }
    }
    /// Most are known by now, or are ordinary fns of the program.
    #[inline]
    fn add(&mut self, t: u32) {
        if t & RINST != 0 {
            if self.o.ipos[(t & (RINST - 1)) as usize] != u32::MAX {
                return;
            }
        } else if t & (RINST - 1) >= self.g.base.fns {
            {
                let t = t & (RINST - 1);
                if (t as usize) < self.fnpos.len() && self.fnpos[t as usize] == (LATE, UNMADE) {
                    self.unmade(t);
                }
                return self.o.ext.note(self.g, t);
            }
        }
        self.add1(t);
    }
    #[inline(never)]
    fn add1(&mut self, t: u32) {
        let g = self.g;
        if t & RINST != 0 {
            let id = (t & (RINST - 1)) as usize;
            let i = if id < g.base.insts as usize && g.unfit(id as u32) {
                match g.again_of(id as u32) {
                    Some(i) => i as usize,
                    None => {
                        self.miss.push(id as u32);
                        return;
                    }
                }
            } else {
                id
            };
            // Made during this walk, by `far`: the next one has room for it.
            if i >= self.o.ipos.len() {
                self.miss.push(i as u32);
                return;
            }
            if self.o.ipos[i] == u32::MAX {
                self.o.ipos[i] = self.o.all.len() as u32;
                self.o.all.push(unsafe { *self.insts.add(i) });
            }
            self.o.ipos[id] = self.o.ipos[i];
        } else {
            // What the image declares may be in this program, or in another image.
            let t = t & (RINST - 1);
            let f = &g.fns[t as usize];
            let t = if t < g.base.fns && f.body == 0 && f.import & OWN != 0 {
                f.import & !OWN
            } else {
                t
            };
            if t < g.base.fns && g.fns[t as usize].body != 0 {
                self.far(t)
            } else {
                self.o.ext.note(g, t);
            }
        }
    }
    /// Fn `t` of the program, which `uncalled::find` took for one that nobody calls.
    #[cold]
    fn unmade(&mut self, t: u32) {
        let i = self.g.instance(t, t::UNIT, 0);
        self.fnpos.set(t as usize, (LATE, i));
        self.g.lates.lock().unwrap().push(t);
        self.miss.push(i);
    }
    /// Fn `t` of an image, which code there names as itself: when that was made it was only declared.
    #[cold]
    fn far(&mut self, t: u32) {
        let g = self.g;
        let i = g.plain_fn(t) & (RINST - 1);
        if i as usize >= self.o.ipos.len() {
            self.miss.push(i);
            return;
        }
        // `wasmlink` numbers fns in advance.
        if g.target.arch == crate::target::Arch::Wasm32 {
            self.o.fars.push(t);
        }
        self.fnpos.set(t as usize, (LATE, i));
        self.add(RINST | i);
    }
    /// The code behind what is new in `lits`.
    fn found(&mut self) {
        let g = self.g;
        while self.n < self.o.lits.len() {
            let o = self.o.lits[self.n];
            self.n += 1;
            if o >= self.base {
                if !self.code.is_empty() {
                    if let Some(x) = self.code.get(&(o as u32)) {
                        self.add(*x);
                    }
                }
                continue;
            }
            let x = g.old_code(o);
            if x != NONE {
                self.o.fnobjs.push((o as u32, x));
                self.add(x);
            }
            // The static of this program that object `i` of the image stands for.
            let mine = |i: usize| {
                let c = g.ob(i).own;
                if c == NONE || g.consts[c as usize].import & OWN == 0 {
                    return NONE;
                }
                let k = &g.consts[c as usize];
                let to = g.consts[(k.import & !OWN) as usize].obj;
                if (to as usize) < self.base {
                    fail(k.tok, "unsupported: a static that the library declares and has");
                }
                to
            };
            let with = |bytes, relocs| {
                let x = g.ob(o);
                g.objs.set(
                    o,
                    Box::into_raw(Box::new(Obj {
                        bytes,
                        relocs,
                        unset: x.unset.clone(),
                        align: x.align,
                        cst: x.cst,
                        var: x.var,
                        own: x.own,
                        val: x.val,
                    })),
                );
            };
            if g.ob(o).relocs.iter().any(|r| mine(r.1 as usize) != NONE) {
                with(
                    g.ob(o).bytes.clone(),
                    g.ob(o)
                        .relocs
                        .iter()
                        .map(|r| {
                            let to = mine(r.1 as usize);
                            (r.0, if to != NONE { to } else { r.1 }, r.2)
                        })
                        .collect(),
                );
            }
            // Code reads its address from here.
            let to = mine(o);
            if to != NONE {
                with(vec![0; g.pw as usize], vec![(0, to, 0)]);
                continue;
            }
            let c = g.ob(o).own;
            if c != NONE
                && g.consts[c as usize].import != 0
                && g.consts[c as usize].val != crate::attr::AT_BOUND
                && g.ob(o).relocs.is_empty()
            {
                g.cells.lock().unwrap().push((o as u32, c));
            }
        }
    }
}
/// A section whose bounds the program asks for: objects that stand for them, `true` for the end, and the statics in it.
pub struct Section {
    name: String,
    bounds: Vec<(u32, bool)>,
    pub members: Vec<u32>,
}
/// Of a program: as `linkme` uses it, statics of several crates are one slice.
pub fn sections(g: &G) -> Vec<Section> {
    use crate::attr::{bound, section_name, BOUND, FIRST, SECTION};
    let l = g.firsts.lock().unwrap();
    let mut out: Vec<Section> = vec![];
    for &(c, _) in l.iter().filter(|x| x.1 == BOUND) {
        let k = &g.consts[c as usize];
        let (name, end) = bound(g, g.link_name_of(k)).unwrap();
        let i = out.iter().position(|s| s.name == name).unwrap_or_else(|| {
            out.push(Section { name, bounds: vec![], members: vec![] });
            out.len() - 1
        });
        out[i].bounds.push((k.obj, end));
    }
    if out.is_empty() {
        return out;
    }
    for &(c, v) in l.iter().filter(|x| x.1 < FIRST && x.1 & SECTION != 0) {
        let n = section_name(g, v & !SECTION);
        if let Some(s) = out.iter_mut().find(|s| s.name == n) {
            s.members.push(c);
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    // As a linker has them, see `Fx::before_main`.
    for s in &mut out {
        s.members
            .sort_by_key(|&c| (std::cmp::Reverse(g.crate_of(g.consts[c as usize].module)), c));
    }
    out
}
/// Lists object `o`, made while bodies were compiled or in an image, and all it points to.
fn reach(g: &G, o: usize, lit: usize, seen: &mut [bool], lits: &mut Vec<usize>) {
    if o < lit && o >= g.base.objs as usize || seen[o] {
        return;
    }
    seen[o] = true;
    lits.push(o);
    for r in &g.ob(o).relocs {
        reach(g, r.1 as usize, lit, seen, lits);
    }
}
/// Objects backing `static`s must stay writable/addressable in data.
pub fn g_static(g: &G, i: usize) -> bool {
    i >= *g.nstr0 as usize && i < *g.nstr1 as usize
}
/// Where the image is made: around the code of the first `kept` batches, which one worker made one behind the other and
/// which have no gaps between them, in the room that `Code` keeps in front of its buffer and after it. The rest of its
/// code is put aside: between its instances there may be some of the library's image. Without such batches it is a new
/// place.
pub struct Around {
    pub img: Img,
    kept: usize,
    by: u32,
    from: usize,
    aside: Vec<u8>,
}
impl Around {
    pub fn new<C: Gen>(cgs: &[C], batches: &[Batch], bases: &[usize], total: usize, threads: usize) -> Self {
        let (by, c) = (batches[0].worker, cgs[batches[0].worker as usize].code());
        if batches[0].start == 0 && bases[0] == crate::macho::HDR && total <= c.bytes() {
            let kept = 1
                + (1..batches.len())
                    .take_while(|&i| {
                        batches[i].worker == by
                            && batches[i].start == batches[i - 1].end
                            && bases[i] == bases[0] + batches[i].start as usize
                    })
                    .count();
            let from = batches[kept - 1].end as usize;
            // The code of an image comes behind that of a small program.
            if kept == batches.len() || c.n - from <= from {
                if total > from && total - from < crate::util::HUGE {
                    crate::util::soon_used(unsafe { c.p.add(from) }, total - from);
                }
                return Around {
                    img: Img(unsafe { c.p.sub(crate::macho::HDR) }),
                    kept,
                    by,
                    from,
                    aside: c.cut_tail(from),
                };
            }
        }
        let img = reserve(total);
        if threads == 1 {
            will_fill(img, total);
        } else {
            all_used(threads, &[(img, total)]);
        }
        Around { img: Img(img), kept: 0, by: NONE, from: 0, aside: vec![] }
    }
    /// Copies the code of batch `i` to its place, offset `at`, if it is not there.
    #[inline]
    pub fn copy<C: Gen>(&self, cgs: &[C], b: &Batch, i: usize, at: usize) -> *mut u8 {
        let to = unsafe { self.img.0.add(at) };
        if i >= self.kept {
            let from = if b.worker == self.by {
                self.aside[b.start as usize - self.from..].as_ptr()
            } else {
                unsafe { cgs[b.worker as usize].code().p.add(b.start as usize) }
            };
            unsafe {
                std::ptr::copy_nonoverlapping(from, to, (b.end - b.start) as usize);
            }
        }
        to
    }
}
/// `f` for each batch, on several threads. One takes the batches that begin in the next 64 KB: most instances are tiny.
pub fn each(threads: usize, bases: &[usize], f: impl Fn(usize) + Sync) {
    const N: usize = 1 << 16;
    let (next, n) = (AtomicUsize::new(0), bases.last().map_or(0, |b| b / N + 1));
    crate::par::par(threads.min(n), |_| loop {
        let k = next.fetch_add(1, Relaxed);
        if k >= n {
            break;
        }
        let from = bases.partition_point(|b| *b < k * N);
        for i in from..bases.len() {
            if bases[i] >= (k + 1) * N {
                break;
            }
            f(i);
        }
    });
}
/// What a format needs: room for its header in front; size of the stubs of imported fns, which begin the `extra` bytes
/// after the code; bytes in front of the data; page size. `desc`: size of what stands for a static of which each thread
/// has a copy, 0: nothing does.
pub struct Shape {
    pub hdr: usize,
    pub stub: usize,
    pub extra: usize,
    pub dhead: usize,
    pub page: usize,
    pub desc: usize,
    /// The statics of which each thread has a copy: `copies`.
    pub each: Vec<usize>,
    /// Size and alignment of what C libraries have for each thread, right in front of the data.
    pub theirs: (usize, usize),
}
/// What the copies of each thread begin with, at `at` in the data: objects and where each of them is; of `size` bytes
/// `file` are there, the others are zeros.
#[derive(Default)]
pub struct Threads {
    pub objs: Vec<(usize, usize)>,
    pub at: usize,
    pub file: usize,
    pub size: usize,
    pub align: usize,
    /// Where the descriptors are.
    pub desc: usize,
}
impl Threads {
    /// Where the bytes of object `i` are, whose address is `at`.
    #[inline]
    pub fn bytes(&self, i: usize, at: u64) -> usize {
        if self.objs.is_empty() {
            at as usize
        } else {
            self.objs.iter().find(|x| x.0 == i).map_or(at as usize, |x| x.1)
        }
    }
}
/// With `-Z layout-seed=N`, for timings: some bytes in front of each batch, less than a line of the cache, others for
/// each N. The code is the same and in the same order, only elsewhere: how fast a program is must not be judged by one
/// place of its code. Then each fn is a batch of its own. Without a seed there are none.
struct Gaps {
    state: Option<u64>,
    step: usize,
}
impl Gaps {
    fn new(g: &G) -> Self {
        Gaps {
            state: g.layout,
            step: if g.target.arch == crate::target::Arch::Arm64 {
                4
            } else {
                1
            },
        }
    }
    /// Splitmix64.
    fn next(&mut self) -> usize {
        let Some(s) = &mut self.state else { return 0 };
        *s = s.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let x = (*s ^ *s >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((x ^ x >> 31) & 63) as usize / self.step * self.step
    }
}
/// Where everything goes, as offsets from the start of the image, which is also the file up to `dend`: code of each
/// batch, `extra`, constants from `cstart` to `at`; a new page at `text`: data from there to `dat`, zeros from `dend`
/// to `vend`. `oaddr`: per object, 0 if left out.
pub struct Place {
    pub thread: Threads,
    /// The objects that may have an address, but for those that stand for code.
    pub objs: Vec<usize>,
    pub batches: Vec<Batch>,
    pub bases: Vec<usize>,
    pub ipos: Vec<u32>,
    pub extra: usize,
    pub cstart: usize,
    pub at: usize,
    pub text: usize,
    pub dat: usize,
    pub dend: usize,
    pub vend: usize,
    pub most: usize, // that a static is aligned to, or 0
    pub oaddr: Vec<u64>,
}
/// Large and all zeros: takes no room in the file.
pub fn zero(o: &Obj) -> bool {
    o.bytes.len() >= 4096 && o.relocs.is_empty() && o.bytes.chunks(64).all(|c| c.iter().fold(0, |a, b| a | b) == 0)
}
/// `MAP=1`: where each fn of the program is, for profiles, as there is no table of symbols. `tools/profile.py` reads
/// it.
#[cold]
fn map(g: &G, batches: &[Batch], bases: &[usize], ipos: &[u32], fnpos: &VArr<(u32, u32)>) {
    let name = |f: u32, args: u32| {
        if f & CLOF != 0 {
            "closure".to_string()
        } else if f < NBF {
            format!("made here {f}")
        } else {
            g.fn_path(f, &g.tuple_of(args))
        }
    };
    let put = |at: usize, n: String| eprintln!("MAP {at:x} {n}");
    for (i, b) in ipos.iter().enumerate() {
        if *b != u32::MAX {
            let x = g.insts[i];
            put(bases[*b as usize], name(x.f, x.args));
        }
    }
    let none = g.intern_tuple(&[]);
    for f in 0..g.fns.len() as u32 {
        let (b, at) = fnpos[f as usize];
        if g.fns[f as usize].body != 0
            && (b, at) != (0, 0)
            && b != LATE
            && (b as usize) < batches.len()
            && (batches[b as usize].start..batches[b as usize].end).contains(&at)
        {
            put(bases[b as usize] + (at - batches[b as usize].start) as usize, name(f, none));
        }
    }
}
/// The address of the code `t` (`Reloc::target`); of an imported fn, that of its stub.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn code_at(
    g: &G,
    batches: &[Batch],
    bases: &[usize],
    ipos: &[u32],
    fnpos: &VArr<(u32, u32)>,
    stubs: usize,
    stub: usize,
    t: u32,
) -> usize {
    if t & RINST != 0 {
        return bases[ipos[(t & (RINST - 1)) as usize] as usize];
    }
    let fi = &g.fns[t as usize];
    if fi.import & OWN != 0 {
        return code_at(g, batches, bases, ipos, fnpos, stubs, stub, fi.import & !OWN);
    }
    if fi.body == 0 {
        stubs + fi.import as usize * stub
    } else {
        let q = fnpos[t as usize];
        if q.0 == LATE {
            return bases[ipos[q.1 as usize] as usize];
        }
        bases[q.0 as usize] + (q.1 - batches[q.0 as usize].start) as usize
    }
}
/// With this bit besides `NUMBER` it is that of a copy, from the register that says where those of a thread are.
pub const THREAD: u64 = 1 << 62;
/// With this bit an address is a number, that of something that is nowhere, see `Obj::nowhere`.
const NUMBER: u64 = 1 << 63;
/// Is an address in `Place::oaddr` a number, which nobody moves? Whoever asks the object itself makes the image build
/// it.
#[inline(always)]
pub fn number(at: u64) -> Option<u64> {
    if at & NUMBER != 0 {
        Some(at & !NUMBER)
    } else {
        None
    }
}
/// Equal constants are one object, the first: programs compare addresses of some, such as those of `RawWakerVTable`s.
/// Large ones are not looked at.
pub fn twins(g: &G, of: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
    use std::{collections::hash_map::Entry, hash::BuildHasher};
    let (mut l, mut seen) = (vec![], crate::HashMap::<u64, usize, Bh>::default());
    for i in of {
        let o = g.ob(i);
        if !o.val || o.var || o.own != NONE || o.bytes.is_empty() || o.bytes.len() > 256 {
            continue;
        }
        match seen.entry(Bh::default().hash_one((&o.bytes, &o.relocs, o.align))) {
            Entry::Occupied(e) => {
                let x = g.ob(*e.get());
                if (&x.bytes, &x.relocs, x.align, &x.unset) == (&o.bytes, &o.relocs, o.align, &o.unset) {
                    l.push((i, *e.get()));
                }
            }
            Entry::Vacant(e) => {
                e.insert(i);
            }
        }
    }
    l
}
/// The statics of the program of which each thread has a copy.
pub fn copies(g: &G, o: &Order) -> Vec<usize> {
    (g.base.objs as usize..*g.nstr1 as usize)
        .chain(o.lits.iter().copied())
        .filter(|i| {
            let o = g.ob(*i);
            o.own != NONE && g.consts[o.own as usize].tls && !o.bytes.is_empty()
        })
        .collect()
}
/// What they are aligned to.
pub fn most(g: &G, each: &[usize]) -> usize {
    each.iter().map(|i| g.ob(*i).align as usize).fold(0, usize::max)
}
/// Places the statics `each`, of which threads have copies, at the start of the data. The descriptors of the Mach-O
/// loader: a fn, a key and where the copy is among those of a thread.
#[cold]
fn threads(
    g: &G,
    mut each: Vec<usize>,
    (size, align): (usize, usize),
    desc: usize,
    dat: &mut usize,
    oaddr: &mut [u64],
) -> Threads {
    let blank = |i: usize| desc == 0 && g.ob(i).relocs.is_empty() && g.ob(i).bytes.iter().all(|b| *b == 0);
    each.sort_by_key(|i| blank(*i));
    let align = most(g, &each).max(align).max(8);
    if size == 0 {
        *dat = a(*dat, align);
    }
    let mut t = Threads { objs: vec![], at: *dat - size, file: size, size, align, desc: 0 };
    for i in each {
        let o = g.ob(i);
        t.size = a(t.size, o.align as usize);
        t.objs.push((i, t.at + t.size));
        t.size += o.bytes.len();
        if !blank(i) {
            t.file = t.size;
        }
    }
    *dat = t.at + t.file;
    if desc != 0 && !t.objs.is_empty() {
        *dat = a(*dat, 8);
        t.desc = *dat;
        for x in &t.objs {
            oaddr[x.0] = *dat as u64;
            *dat += desc;
        }
    }
    // Those of the program itself end where that register points to.
    if desc == 0 {
        for x in &t.objs {
            oaddr[x.0] = NUMBER | THREAD | (x.1 - t.at).wrapping_sub(a(t.size, align)) as u32 as u64;
        }
    }
    t
}
pub fn place(g: &G, o: Order, fnobjs: &[(u32, u32)], fnpos: &VArr<(u32, u32)>, s: Shape) -> Place {
    let (first, lit) = (g.base.objs as usize, *g.nstr1 as usize);
    let Order { all: batches, lits, ipos, .. } = o;
    let mut bases = Vec::with_capacity(batches.len());
    let mut at = s.hdr;
    let mut gaps = Gaps::new(g);
    for b in &batches {
        at = crate::nudge::next(at + gaps.next(), b.fit);
        bases.push(at);
        at += (b.end - b.start) as usize;
    }
    if std::env::var_os("MAP").is_some() {
        map(g, &batches, &bases, &ipos, fnpos);
    }
    let extra = at;
    at += s.extra;
    // Objects: pointer-free, immutable byte strings go to text, the rest to data.
    let mut oaddr = vec![0u64; g.objs.len()];
    let ob = |i: usize| g.ob(i);
    let cstart = at;
    // Code that only fns nobody calls take the address of is not there.
    let there = |t: u32| {
        if t & RINST == 0 {
            fnpos[t as usize] != (LATE, UNMADE)
        } else {
            ipos[(t & (RINST - 1)) as usize] != u32::MAX
        }
    };
    for x in fnobjs.iter() {
        if there(x.1) {
            oaddr[x.0 as usize] = code_at(g, &batches, &bases, &ipos, fnpos, extra, s.stub, x.1) as u64;
        }
    }
    let same = twins(g, (first..lit).chain(lits.iter().copied()));
    for x in &same {
        oaddr[x.0] = 1;
    }
    // Those have their place at the start of the data.
    let sections = sections(g);
    let of = |s: &Section| -> Vec<usize> {
        s.members
            .iter()
            .map(|c| g.consts[*c as usize].obj as usize)
            .filter(|o| *o != 0)
            .collect()
    };
    for s in &sections {
        for i in of(s).into_iter().chain(s.bounds.iter().map(|b| b.0 as usize)) {
            oaddr[i] = 1;
        }
    }
    for i in first..lit {
        let o = ob(i);
        if oaddr[i] == 0 && o.nowhere() {
            oaddr[i] = NUMBER | o.align as u64;
        }
        if o.align == 1 && oaddr[i] == 0 && o.relocs.is_empty() && !g_static(g, i) {
            oaddr[i] = at as u64;
            at += o.bytes.len();
        }
    }
    // String literals of function bodies were numbered in whatever order the workers met them. Laying
    // them out by first use makes the output reproducible and drops those used only by dead code.
    for &i in &lits {
        let o = ob(i);
        if oaddr[i] == 0 && o.nowhere() {
            oaddr[i] = NUMBER | o.align as u64;
        }
        if o.align == 1 && oaddr[i] == 0 && o.relocs.is_empty() && !o.var {
            oaddr[i] = at as u64;
            at += o.bytes.len();
        }
    }
    let text = a(at, s.page);
    let mut dat = text + s.dhead;
    let thread = if s.each.is_empty() && s.theirs.0 == 0 {
        Threads::default()
    } else {
        threads(g, s.each, s.theirs, s.desc, &mut dat, &mut oaddr)
    };
    let (mut zeros, mut most) = (vec![], thread.align);
    for s in &sections {
        let l = of(s);
        most = l.iter().map(|i| ob(*i).align as usize).fold(most.max(8), usize::max);
        dat = a(dat, l.iter().map(|i| ob(*i).align as usize).fold(8, usize::max));
        let from = dat;
        for i in l {
            dat = a(dat, ob(i).align.max(1) as usize);
            oaddr[i] = dat as u64;
            dat += ob(i).bytes.len();
        }
        for b in &s.bounds {
            oaddr[b.0 as usize] = if b.1 { dat } else { from } as u64;
        }
    }
    for i in first..lit {
        let o = ob(i);
        if oaddr[i] != 0 {
            continue;
        }
        if zero(o) {
            zeros.push(i);
            continue;
        }
        most = most.max(o.align as usize);
        dat = a(dat, o.align.max(8) as usize);
        oaddr[i] = dat as u64;
        dat += o.bytes.len();
    }
    // Values of associated consts, evaluated for instances, and of consts and statics of other crates.
    for &i in &lits {
        let o = ob(i);
        if oaddr[i] == 0 && (o.align != 1 || !o.relocs.is_empty() || o.var) {
            if o.var && zero(o) {
                zeros.push(i);
                continue;
            }
            most = most.max(o.align as usize);
            dat = a(dat, o.align.max(8) as usize);
            oaddr[i] = dat as u64;
            dat += o.bytes.len();
        }
    }
    let dend = a(dat, s.page);
    let mut vend = dend;
    for &i in &zeros {
        let al = ob(i).align;
        most = most.max(al as usize);
        vend = a(vend, al.max(16) as usize);
        oaddr[i] = vend as u64;
        vend += ob(i).bytes.len();
    }
    for &(i, j) in &same {
        oaddr[i] = oaddr[j];
    }
    let mut objs = lits;
    objs.extend(first..lit);
    Place {
        objs,
        thread,
        most,
        bases,
        ipos,
        extra,
        cstart,
        at,
        text,
        dat,
        dend,
        vend: a(vend, s.page),
        oaddr,
        batches,
    }
}
