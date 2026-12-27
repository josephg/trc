//! What the writers of all file formats share: which code and data get into the program, in which order, and where.
//!  The way of a program through this file, called by `compile.rs` and by the writers `elf.rs`, `macho.rs`,
//! `wasmlink.rs`:
//! 1. `order` starts at the fns of the program and finds all instances and objects that they need: an `Order`.
//! 2. `externs`, `drop_dead_imports`, `imports`, `extern_statics`, `native_libs` say what comes from elsewhere.
//! 3. `place` gives everything an address: a `Place`. From then on `CodeAddresses` finds that of any code.
//! 4. `Site` is the memory in which the program is put together, `each_batch` goes over its code on several threads.
//!
//! Numbers that go around here:
//! - an object is an index into `G::objs`. From 0 on come those of an image (a library that was compiled before), from
//!   `G::base.objs` on those of the source, among them all statics, and from `G::nstr1` on those that were made while
//!   bodies were compiled. The last ones have their numbers from whichever thread came first, so nothing in the
//!   program may depend on them;
//! - a `CodeRef` is code: a fn, an index into `G::fns`, or an instance of a generic one, an index into `G::insts`;
//! - a batch is a piece of code that stays together, an index into `Order::batches`.
use crate::{cg::*, glob::*, unwind::part, util::*};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// A run of consecutive functions compiled by one worker, or the code of one instance. The other fields say which part
/// of the worker's tables belongs to it, each from the first up to the end.
#[derive(Clone, Copy, Default)]
pub struct Batch {
    pub worker: u32,
    /// Bytes of the worker's code.
    pub start: u32,
    pub end: u32,
    pub first_reloc: u32,
    pub end_reloc: u32,
    /// Frames, in `Unw::frs`.
    pub first_frame: u32,
    pub end_frame: u32,
    /// Places that can panic, see `Sites`.
    pub first_site: u32,
    pub end_site: u32,
    /// Fns of the program. An instance has none: with it `end_fn` is not 0 if its code could not be made.
    pub first_fn: FnId,
    pub end_fn: FnId,
    /// Where in a line of the cache the code may begin, see `Nudge::need`.
    pub fit: [u32; 2],
}
impl Batch {
    /// Of an instance whose code could not be made.
    const FAILED: FnId = FnId::at(u32::MAX);
    /// The fns of the program that are in it.
    pub fn fns(&self) -> impl DoubleEndedIterator<Item = FnId> + ExactSizeIterator + Clone + use<> {
        self.first_fn.run(self.end_fn.bits() - self.first_fn.bits())
    }
    pub fn has_failed(&self) -> bool {
        self.end_fn != FnId::at(0)
    }
    pub fn fail(&mut self) {
        self.end_fn = Self::FAILED;
    }
}
crate::zeroed! {
    Batch { worker start end first_reloc end_reloc first_frame end_frame first_site end_site first_fn end_fn fit }
    FnPlace { batch at }
}

impl Batch {
    /// From here on what `code` makes belongs to this batch, until `finish`.
    pub fn begin<C: Gen>(&mut self, code: &C) {
        self.start = code.code().n as u32;
        self.first_reloc = code.relocs().len() as u32;
        self.first_frame = code.unw().frs.len() as u32;
        self.first_site = code.sites().count();
    }

    pub fn finish<C: Gen>(&mut self, code: &C) {
        self.end = code.code().n as u32;
        self.end_reloc = code.relocs().len() as u32;
        self.end_frame = code.unw().frs.len() as u32;
        self.end_site = code.sites().count();
        self.fit = code.need();
    }

    pub fn size(&self) -> usize {
        (self.end - self.start) as usize
    }

    /// Its relocations, in the order of the code. They count from the start of the worker's code, not of the batch.
    #[inline]
    pub fn relocs<'a, C: Gen>(&self, cgs: &'a [C]) -> &'a [Reloc] {
        &cgs[self.worker as usize].relocs()[self.first_reloc as usize..self.end_reloc as usize]
    }
}

/// Where the code of a fn is. The table with one for each fn is called `fnpos` everywhere; all 0 is one that is not
/// compiled yet.
#[derive(Clone, Copy, PartialEq)]
pub struct FnPlace {
    /// `AS_INSTANCE`, or the batch.
    batch: u32,
    /// The instance, or the offset in the worker's code.
    at: u32,
}

/// `FnPlace`, taken apart.
pub enum Where {
    Batch {
        batch: u32,
        at: u32,
    },
    /// Its code is made as that of a generic fn without arguments: later than the other bodies, or only when it turns
    /// out to be needed.
    Instance(u32),
    /// `uncalled::find` thinks that nobody calls it, so there is no code. If somebody does, `Walk::made_late` has it
    /// made.
    Unmade,
}

impl FnPlace {
    const AS_INSTANCE: u32 = u32::MAX;
    pub const UNMADE: FnPlace = FnPlace { batch: Self::AS_INSTANCE, at: u32::MAX };

    pub fn in_batch(batch: u32, at: u32) -> FnPlace {
        FnPlace { batch, at }
    }

    pub fn instance(i: u32) -> FnPlace {
        FnPlace { batch: Self::AS_INSTANCE, at: i }
    }

    #[inline]
    pub fn get(self) -> Where {
        if self.batch != Self::AS_INSTANCE {
            Where::Batch { batch: self.batch, at: self.at }
        } else if self.at == Self::UNMADE.at {
            Where::Unmade
        } else {
            Where::Instance(self.at)
        }
    }

    /// The batch and the offset in the worker's code, if it is compiled with the bodies of the program.
    #[inline]
    pub fn batch(self) -> Option<(u32, u32)> {
        (self.batch != Self::AS_INSTANCE).then_some((self.batch, self.at))
    }
}

/// `x` rounded up to a multiple of `n`, a power of two.
pub fn align_up(x: usize, n: usize) -> usize {
    (x + n - 1) & !(n - 1)
}

/// The memory of the finished program while several threads write it, by places from its beginning. Each writes and
/// reads only the bytes of the batches, symbols or pages that it took for itself: whoever hands out work sees to that.
/// That nobody goes beyond the end is looked at here.
#[derive(Clone, Copy)]
pub struct Img {
    p: *mut u8,
    n: usize,
}
// SAFETY: see above.
unsafe impl Sync for Img {}
impl Img {
    /// `p`: so many bytes that nobody else has.
    fn new(p: *mut u8, n: usize) -> Img {
        Img { p, n }
    }
    /// New memory, which all threads will write.
    pub fn reserve(n: usize, threads: usize) -> Img {
        let p = reserve(n);
        all_used(threads, &[(p, n)]);
        Img { p, n }
    }
    #[inline]
    fn at(&self, at: usize, n: usize) -> *mut u8 {
        assert!(at <= self.n && n <= self.n - at, "written beyond the end of the program");
        self.p.wrapping_add(at)
    }
    #[inline]
    pub fn put(&self, at: usize, b: &[u8]) {
        // SAFETY: there is room, and only this thread is there.
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), self.at(at, b.len()), b.len()) };
    }
    pub fn clear(&self, at: usize, n: usize) {
        // SAFETY: as in `put`.
        unsafe { std::ptr::write_bytes(self.at(at, n), 0, n) };
    }
    /// What has been written there.
    pub fn part(&self, at: usize, n: usize) -> &[u8] {
        // SAFETY: there is so much, and nobody writes it while this thread looks at it.
        unsafe { std::slice::from_raw_parts(self.at(at, n), n) }
    }
    #[inline]
    pub fn byte(&self, at: usize) -> u8 {
        self.part(at, 1)[0]
    }
    #[inline]
    pub fn word(&self, at: usize) -> u32 {
        u32::from_le_bytes(*self.part(at, 4).first_chunk().unwrap())
    }
    #[inline]
    pub fn put_word(&self, at: usize, x: u32) {
        self.put(at, &x.to_le_bytes());
    }
    /// All of it, when it is done.
    pub fn done(self) -> (*mut u8, usize) {
        (self.p, self.n)
    }
}

/// The place of `x` in the list, where it is put if it is new.
pub fn number_in<'a>(list: &mut Vec<&'a str>, x: &'a str) -> usize {
    list.iter().position(|y| *y == x).unwrap_or_else(|| {
        list.push(x);
        list.len() - 1
    })
}

// ---- Libraries ----

/// Kinds of libraries. They are numbers as images store them.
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
    let mut from_attributes = g.libs.lock().unwrap().clone();
    from_attributes.sort();
    let mut libs = g.crates.last().unwrap().libs.clone();
    for (_, name, kind) in from_attributes {
        if !libs.contains(&(name.clone(), kind)) {
            libs.push((name, kind));
        }
    }
    libs
}

/// The libraries of the program, without those of C, which are there anyway.
#[derive(Default)]
pub struct Native {
    /// The names by which the loader finds the dynamic ones.
    pub dynamic: Vec<String>,
    /// The files of these, as far as they are files here.
    pub files: Vec<String>,
    /// The files of the static ones.
    pub archives: Vec<String>,
}

/// Where the system has its libraries, if it is one like that of the target, and there they are files.
pub fn system_dirs(g: &G) -> &'static [&'static str] {
    if g.target.name != crate::target::host().name {
        return &[];
    }
    match g.target.os {
        "linux" => &[
            "/lib/x86_64-linux-gnu",
            "/usr/lib/x86_64-linux-gnu",
            "/lib64",
            "/usr/lib64",
            "/lib",
            "/usr/lib",
            "/usr/local/lib",
        ],
        "freebsd" => &["/lib", "/usr/lib", "/usr/local/lib"],
        _ => &[],
    }
}

/// Where a name from an `extern` block is declared, or 0, and what stands for it in code.
pub struct ExternName {
    pub declared: u32,
    pub targets: Vec<RelocTarget>,
}
#[cold]
pub fn extern_name_places(g: &G, name: &str) -> ExternName {
    let mut found = ExternName { declared: 0, targets: vec![] };
    // Those of this crate last: the last one tells the place.
    for f in g.all(&g.fns).filter(|&f| is_extern(g, f) && g.link_name(&g.fns[f]) == name) {
        found.declared = g.fns[f].sig - 1;
        found.targets.push(RelocTarget::Code(CodeRef::of_fn(f)));
    }
    for (object, c) in g.cells_here().lock().unwrap().iter() {
        if g.link_name_of(&g.consts[*c]) == name {
            found.declared = g.consts[*c].tok - 1;
            found.targets.push(RelocTarget::Object(*object as usize));
        }
    }
    found
}

/// `soname`: what a file says that its name is, or `None` if it is no library.
pub fn native_libs(g: &G, soname: &dyn Fn(&[u8]) -> Option<String>) -> Native {
    // Those of the crates that depend on others come first, as a linker wants them.
    let mut wanted: Vec<(String, u64)> = vec![];
    let of_others = g.crates.iter().rev().skip(1).flat_map(|c| c.libs.iter().cloned());
    for x in of_others.chain(own_libs(g)) {
        if !wanted.contains(&x) {
            wanted.push(x);
        }
    }
    let (mut dynamic, mut files, mut archives) = (vec![], vec![], vec![]);
    if wanted.is_empty() {
        return Native::default();
    }

    let mac = g.target.os == "macos";
    let dirs = crate::image::DIRS.lock().unwrap().clone();
    let system_dirs = system_dirs(g);
    let in_dirs = |file: &str| {
        dirs.iter()
            .map(|d| &d[..])
            .chain(system_dirs.iter().copied())
            .map(|d| format!("{d}/{file}"))
            .find(|p| std::path::Path::new(p).is_file())
    };
    let find = |file: &str| in_dirs(file).or_else(|| if system_dirs.is_empty() { None } else { of_gcc(file) });

    for (name, kind) in wanted {
        if kind == ARCHIVE {
            if !std::path::Path::new(&name).is_file() {
                fail(0, format!("cannot find the library `{name}`"));
            }
            archives.push(name);
            continue;
        }
        if g.target.os == "freebsd" && kind == LIB {
            if let Some(x) = crate::elf::BSD.iter().find(|x| x.0 == name) {
                dynamic.push(x.1.into());
                continue;
            }
        }
        if kind != FRAMEWORK && matches!(&name[..], "c" | "m" | "pthread" | "dl" | "rt" | "util" | "System") {
            continue;
        }
        // What gets a panic up the stack. For linkers there is only a script somewhere, the loader knows it by this
        // name.
        if !mac && kind == LIB && name == "gcc_s" {
            dynamic.push("libgcc_s.so.1".into());
            continue;
        }
        if kind == FRAMEWORK && !mac {
            fail(0, "link kind `framework` is only supported on Apple targets");
        }

        let file = if kind == FRAMEWORK {
            format!("{name}.framework/{name}")
        } else if mac {
            format!("lib{name}.dylib")
        } else {
            format!("lib{name}.so")
        };
        let archive = || find(&format!("lib{name}.a"));
        if kind == STATIC {
            archives.push(archive().unwrap_or_else(|| no_static(&name)));
            continue;
        }
        // As a linker, takes a static one if there is no other.
        let path = find(&file);
        if path.is_none() {
            if let Some(p) = archive() {
                archives.push(p);
                continue;
            }
        }

        files.extend(path.clone());
        let its_name = match path {
            Some(p) => std::fs::read(&p)
                .ok()
                .and_then(|f| soname(&f))
                .unwrap_or_else(|| fail(0, format!("unsupported: `{p}` is no library for this target"))),
            None if !mac => {
                fail(0, format!("cannot find the library `{name}`: `{file}` is not in a directory given by `-L`"))
            }
            None if kind == FRAMEWORK => format!("/System/Library/Frameworks/{file}"),
            None => format!("/usr/lib/{file}"),
        };
        // The libraries of a Mac are in a cache and not in files: only the loader knows whether there is such a one.
        #[cfg(target_os = "macos")]
        if mac && its_name.starts_with('/') {
            extern "C" {
                fn dlopen_preflight(p: *const std::ffi::c_char) -> bool;
            }
            let c = std::ffi::CString::new(&its_name[..]).unwrap_or_default();
            if !unsafe { dlopen_preflight(c.as_ptr()) } {
                fail(
                    0,
                    format!(
                        "cannot find the library `{name}`: neither in a directory given by `-L`, nor as `{its_name}`"
                    ),
                );
            }
        }
        // A library may be made without a name in it: then its file is the name.
        let its_name = if its_name.is_empty() { file } else { its_name };
        if !dynamic.contains(&its_name) {
            dynamic.push(its_name);
        }
    }
    Native { dynamic, files, archives }
}

/// The file `file` in the directory of the newest gcc: what C++ needs is there.
#[cold]
fn of_gcc(file: &str) -> Option<String> {
    let versions = std::fs::read_dir("/usr/lib/gcc/x86_64-linux-gnu").ok()?;
    let number = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.split('.').next()?.parse().ok())
            .unwrap_or(0u32)
    };
    versions
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join(file).is_file())
        .max_by_key(|p| number(p))
        .map(|p| p.join(file).to_string_lossy().into_owned())
}

fn no_static(name: &str) -> ! {
    fail(
        0,
        format!(
            "could not find native static library `{name}`, perhaps an -L flag is missing? There is no `lib{name}.a` \
            in the directories that it gives"
        ),
    )
}

/// The static libraries of a library must be there when it is made, though only a program needs them.
pub fn check_static_libs(g: &G) {
    for (name, kind) in own_libs(g) {
        let there = |d: &String| std::path::Path::new(&format!("{d}/lib{name}.a")).is_file();
        if kind == STATIC && !crate::image::DIRS.lock().unwrap().iter().any(there) {
            no_static(&name);
        }
    }
}

// ---- What the program imports ----

/// The address of fn or static `f` of ours, an export that a C library asks for.
pub fn own_address(
    g: &G,
    f: LinkedBits,
    fnpos: &VArr<FnPlace, FnId>,
    code: &dyn Fn(CodeRef) -> usize,
    object_at: &[u64],
) -> i64 {
    let at = match f.get() {
        Linked::Static(c) => {
            let at = object_at[g.consts[c].obj.peek() as usize];
            number(at).unwrap_or(at) as usize
        }
        // Of another crate, and never made for this program.
        Linked::Fn(f) if f < g.base.fns && fnpos[f].batch().is_some() => 0,
        Linked::Fn(f) => code(CodeRef::of_fn(f)),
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
pub fn externs(g: &G, o: &Order, all: bool) -> Vec<FnId> {
    let mut externs: Vec<FnId> = g
        .own_fns()
        .filter(|&f| is_extern(g, f) && g.meant(f).is_none() && (all || o.ext.used[f.behind(o.ext.first) as usize]))
        .collect();
    externs.extend(&o.ext.of_others);
    externs
}

/// Without a body, and not of a trait.
#[inline]
fn is_extern(g: &G, f: FnId) -> bool {
    let f = &g.fns[f];
    !f.has_body() && f.home.is_own()
}

impl G {
    /// The cells of this program: linking drops those that it does not need, which others may.
    pub fn cells_here(&self) -> &std::sync::Mutex<Vec<(u32, ConstId)>> {
        if self.win.no == 0 {
            &self.cells
        } else {
            &self.own_cells
        }
    }
    /// Declared fn `f` is import `n` of this program.
    fn set_number(&self, f: FnId, n: u32) {
        self.numbers.get_mut().insert(f, n);
    }
    pub fn number_of(&self, f: FnId) -> usize {
        self.numbers.get(&f).copied().unwrap_or(0) as usize
    }
}

thread_local!(
    /// Memory in which this thread puts a program together, and how much; until `image_is_written`.
    static IMAGE: std::cell::Cell<(*mut u8, usize)> = const { std::cell::Cell::new((std::ptr::null_mut(), 0)) }
);
fn image_memory(total: usize) -> *mut u8 {
    let p = crate::util::lend(total);
    IMAGE.set((p, total));
    p
}
/// Nobody needs the last program of this thread any more.
pub fn image_is_written() {
    let (p, n) = IMAGE.replace((std::ptr::null_mut(), 0));
    if n != 0 {
        crate::util::hand_back(p, n);
    }
}

/// The names of the imported fns, and the number of `exit`. `number_of` gives the number of the name then.
pub fn imports<'g>(g: &'g G, externs: &[FnId]) -> (Vec<&'g str>, usize) {
    let mut names = vec![];
    for &f in externs {
        let name = g.link_name(&g.fns[f]);
        if let Some(main) = g.main.peek().filter(|_| name == "main" && !g.feat(crate::mac::NOMAIN)) {
            fail(g.fns[main].sig - 1, "entry symbol `main` declared multiple times");
        }
        let n = number_in(&mut names, name) as u32;
        g.set_number(f, n);
    }
    let exit = number_in(&mut names, "exit");
    (names, exit)
}

/// The import that ends the program when nobody catches a panic; it gets 101.
pub fn end_import<'g>(g: &'g G, names: &mut Vec<&'g str>, exit: usize) -> usize {
    if g.aborts {
        number_in(names, "abort")
    } else {
        exit
    }
}

/// Code that a program has if it can panic, and the table behind it. See `Table`.
pub struct Panics {
    pub table: crate::places::Table,
    /// The numbers of these imports.
    pub write: usize,
    pub abort: usize,
    /// `Order::report`.
    pub report: CodeRef,
}

impl Panics {
    pub fn new<C: Gen>(g: &G, cgs: &[C], o: &Order, names: &mut Vec<&str>) -> Option<Panics> {
        if o.report == CodeRef::NONE {
            return None;
        }
        let table = crate::places::Table::new(g, cgs, &o.batches)?;
        Some(Panics {
            table,
            write: number_in(names, "write"),
            abort: number_in(names, "abort"),
            report: o.report,
        })
    }

    /// How much room it needs with `code` bytes of code.
    pub fn size(&self, code: usize) -> usize {
        (code + self.table.b.len()).next_multiple_of(16)
    }
}

/// The statics from `extern` blocks that code or data refer to, as (object, import), in the order of the references.
/// Such an object stands for the slot with the address of the static, which the loader fills in. Puts the names among
/// the imports.
#[inline]
pub fn extern_statics<'g, C: Gen>(g: &'g G, cgs: &[C], o: &Order, names: &mut Vec<&'g str>) -> Vec<(usize, usize)> {
    let cells = g.cells_here().lock().unwrap();
    if cells.is_empty() {
        return vec![];
    }
    let static_of: crate::HashMap<u32, ConstId, Bh> = cells.iter().copied().collect();
    let mut found: Vec<(usize, usize)> = vec![];
    let mut add = |object: u32| {
        let Some(&c) = static_of.get(&object) else { return };
        if found.iter().any(|x| x.0 == object as usize) {
            return;
        }
        let name = g.link_name_of(&g.consts[c]);
        found.push((object as usize, number_in(names, name)));
    };
    for b in &o.batches {
        for r in b.relocs(cgs) {
            if let RelocTarget::Object(object) = r.refers_to() {
                add(object as u32);
            }
        }
    }
    for i in (g.base.objs as usize..g.nstr1.peek() as usize).chain(o.literals.iter().copied()) {
        for r in &g.ob(i).relocs {
            add(r.1);
        }
    }
    found
}

/// The imports that a program can do without: all but the first `strong` that only statics of `G::weaks` are for.
pub fn weak_imports(g: &G, statics: &[(usize, usize)], strong: usize) -> Vec<usize> {
    let cells = g.cells_here().lock().unwrap();
    let is_weak = |object: usize| cells.iter().any(|x| x.0 as usize == object && g.consts[x.1].val.peek() != 0);
    statics
        .iter()
        .map(|x| x.1)
        .filter(|&import| import >= strong && statics.iter().all(|x| x.1 != import || is_weak(x.0)))
        .collect()
}

/// Names that are in every libc, so that nobody need look for whether they are used.
#[rustfmt::skip] // a list to look things up in
const LIBC: [&str; 75] = [
    "__cxa_atexit", "__errno_location", "__error", "_exit", "abort", "abs", "atoi", "bsearch", "calloc", "clock",
    "clock_gettime", "close", "dlopen", "dlsym", "dup", "dup2", "execve", "exit", "fclose", "fflush", "fgets", "fopen",
    "fork", "fprintf", "fputc", "fputs", "fread", "free", "fwrite", "getchar", "getenv", "getpid", "gettimeofday",
    "isatty", "kill", "labs", "lseek", "malloc", "memchr", "memcmp", "memcpy", "memmove", "memset", "mmap", "munmap",
    "nanosleep", "open", "perror", "pipe", "posix_memalign", "pthread_create", "pthread_join", "putchar", "puts",
    "qsort", "rand", "read", "realloc", "sbrk", "signal", "sleep", "snprintf", "sprintf", "srand", "strcmp", "strcpy",
    "strlen", "strncmp", "strtol", "time", "unlink", "usleep", "waitpid", "write", "printf",
];

/// Is `name`, declared in `module`, sure to exist? That is what every libc has, what std declares, which is there
/// wherever it runs, what need not be there (`name@`), and on a Mac the unwinder's, which are in the library that has
/// all of `LIBC`.
fn exists(g: &G, module: u32, name: &str) -> bool {
    g.in_lib(module)
        || LIBC.contains(&name)
        || name.ends_with('@')
        || g.target.os == "macos" && name.starts_with("_Unwind_")
}
pub fn fn_exists(g: &G, f: FnId) -> bool {
    let f = &g.fns[f];
    exists(g, f.module, g.link_name(f))
}
pub fn static_exists(g: &G, c: ConstId) -> bool {
    let c = &g.consts[c];
    exists(g, c.module, g.link_name_of(c))
}
/// Is it in every libc?
pub fn is_common(name: &str) -> bool {
    LIBC.contains(&name)
}

/// Leaves only those of the imported fns `externs` and of `G::cells` that something refers to that `main` gets to. A
/// program does not start if an import does not exist, and to a linker that throws away what nothing uses the others
/// would not matter. The search ends when all are found: mostly at once.
pub fn drop_dead_imports<C: Gen>(
    g: &G,
    cgs: &[C],
    o: &Order,
    fnpos: &VArr<FnPlace, FnId>,
    code_objects: &[(u32, CodeRef)],
    externs: &mut Vec<FnId>,
) {
    use std::collections::{HashMap, HashSet};
    // Whether these are used does not matter, as they exist.
    if g.cells_here().lock().unwrap().iter().all(|x| static_exists(g, x.1)) && externs.iter().all(|f| fn_exists(g, *f))
    {
        return;
    }

    let cells: HashMap<u32, ConstId, Bh> = g.cells_here().lock().unwrap().iter().copied().collect();
    let to_extern = |f: FnId| RelocTarget::Code(CodeRef::of_fn(f));
    let to_cell = |c: u32| RelocTarget::Object(c as usize);
    let mut left: HashSet<RelocTarget, Bh> = externs
        .iter()
        .map(|f| to_extern(*f))
        .chain(cells.keys().map(|c| to_cell(*c)))
        .collect();
    let mut todo: Vec<RelocTarget> = g.roots().into_iter().map(to_extern).collect();
    todo.extend(o.helpers.iter().map(|f| to_extern(*f)));
    todo.extend(o.unwind_parts(g).map(RelocTarget::Code));
    visit(g, cgs, o, fnpos, code_objects, todo, &mut |t| {
        let is_cell = match t {
            RelocTarget::Object(x) if cells.contains_key(&(x as u32)) => true,
            RelocTarget::Object(_) => return Seen::Follow,
            RelocTarget::Code(x) if x.as_instance().is_some() => return Seen::Follow,
            _ => false,
        };
        left.remove(&t);
        if left.is_empty() {
            Seen::Stop
        } else if is_cell {
            Seen::NotItsCode
        } else {
            Seen::Follow
        }
    });

    // Code that never runs calls whatever comes first.
    externs.retain(|&f| {
        let dead = left.contains(&to_extern(f));
        if dead {
            g.set_number(f, 0);
        }
        !dead
    });
    g.cells_here().lock().unwrap().retain(|c| !left.contains(&to_cell(c.0)));
}

/// The first of the instances and fns in `want` that `main`, a static or an exported fn gets to.
#[cold]
pub fn first_reached<C: Gen>(
    g: &G,
    cgs: &[C],
    o: &Order,
    fnpos: &VArr<FnPlace, FnId>,
    want: &[CodeRef],
) -> Option<CodeRef> {
    let mut todo: Vec<RelocTarget> = g.roots().into_iter().map(|f| RelocTarget::Code(CodeRef::of_fn(f))).collect();
    todo.extend(
        g.own_consts()
            .map(|i| &g.consts[i])
            .filter(|k| k.kind.is_static() && k.obj.peek() != 0)
            .map(|k| RelocTarget::Object(k.obj.peek() as usize)),
    );
    let mut found = None;
    visit(g, cgs, o, fnpos, &o.code_objects, todo, &mut |t| match t {
        RelocTarget::Code(code) if want.contains(&code) => {
            found = Some(code);
            Seen::Stop
        }
        _ => Seen::Follow,
    });
    found
}

/// How `visit` goes on.
enum Seen {
    /// That is enough.
    Stop,
    Follow,
    /// An object that stands for code does not count as that code here.
    NotItsCode,
}

/// Goes through all that is reached from `todo`. `see` gets each object, instance and fn, once; code as
/// `RelocTarget::Code`, however it is referred to. Batches are too coarse for this: a batch has many fns, and only one
/// of them may be reached. So this looks at the part of its relocations that lies within the fn.
fn visit<C: Gen>(
    g: &G,
    cgs: &[C],
    o: &Order,
    fnpos: &VArr<FnPlace, FnId>,
    code_objects: &[(u32, CodeRef)],
    mut todo: Vec<RelocTarget>,
    see: &mut dyn FnMut(RelocTarget) -> Seen,
) {
    let code_of: crate::HashMap<u32, CodeRef, Bh> = code_objects.iter().copied().collect();
    let mut seen_fns = vec![false; g.fns.len()];
    let mut seen_instances = vec![false; o.batch_of.len()];
    let mut seen_objects = vec![false; g.objs.len()];
    let is_new = |seen: &mut bool| !std::mem::replace(seen, true);

    while let Some(t) = todo.pop() {
        let code = match t {
            RelocTarget::Routine(_) => continue,
            RelocTarget::Object(x) => {
                if !is_new(&mut seen_objects[x]) {
                    continue;
                }
                let next = see(t);
                if matches!(next, Seen::Stop) {
                    return;
                }
                if let Some(c) = code_of.get(&(x as u32)).filter(|_| matches!(next, Seen::Follow)) {
                    todo.push(RelocTarget::Code(*c));
                }
                todo.extend(g.ob(x).relocs.iter().map(|r| RelocTarget::Object(r.1 as usize)));
                continue;
            }
            RelocTarget::Code(x) | RelocTarget::Address(x) => x,
        };

        // Its batch, and the part of the worker's code that is its own.
        let (b, from, to) = if let Some(i) = code.as_instance() {
            if !is_new(&mut seen_instances[i as usize]) {
                continue;
            }
            if matches!(see(RelocTarget::Code(code)), Seen::Stop) {
                return;
            }
            (&o.batches[o.batch_of[i as usize] as usize], 0, u32::MAX)
        } else {
            let number = code.as_fn().unwrap();
            if !is_new(&mut seen_fns[number.row()]) {
                continue;
            }
            if let Some(own) = g.meant(number).filter(|_| !g.fns[number].has_body()) {
                // Declared here, and in the program under its own name.
                todo.push(RelocTarget::Code(CodeRef::of_fn(own)));
                continue;
            }
            if matches!(see(RelocTarget::Code(code)), Seen::Stop) {
                return;
            }
            if !g.fns[number].has_body() {
                continue;
            }
            match fnpos[number].get() {
                Where::Unmade => continue,
                // Exported by another crate, and no static library asks for it: `order` has left it out.
                Where::Instance(i) if o.batch_of[i as usize] == u32::MAX => continue,
                Where::Instance(i) => {
                    todo.push(RelocTarget::Code(CodeRef::of_instance(i)));
                    continue;
                }
                Where::Batch { batch, at } => {
                    let b = &o.batches[batch as usize];
                    // Up to the next one that has its code there.
                    let end = number
                        .nth(1)
                        .run(b.end_fn.behind(number) - 1)
                        .filter(|&f| g.fns[f].has_body() && g.fns[f].np == 0)
                        .find_map(|f| fnpos[f].batch())
                        .map_or(u32::MAX, |x| x.1);
                    (b, at, end)
                }
            }
        };
        let relocs = b.relocs(cgs);
        let relocs = &relocs[relocs.partition_point(|r| r.at < from)..];
        todo.extend(relocs.iter().take_while(|r| r.at < to).map(|r| r.refers_to()));
        if o.unwinds {
            let for_unwinder = cgs[b.worker as usize].unw().refs_in(from.max(b.start), to.min(b.end));
            todo.extend(for_unwinder.map(RelocTarget::Code));
        }
    }
}

// ---- Which code and data get into the program ----

/// What is in the program, in the order in which it gets there.
pub struct Order {
    /// Objects that stand for code, and that code: those of the program, and those of the image that something refers
    /// to.
    pub code_objects: Vec<(u32, CodeRef)>,
    /// Those with the fns of the program, and after them the instances that are reachable, one batch each.
    pub batches: Vec<Batch>,
    /// By instance: its number in `batches`, or `u32::MAX` if it is not reachable.
    pub batch_of: Vec<u32>,
    /// The reachable ones of the objects that were made for bodies or are of an image.
    pub literals: Vec<usize>,
    ext: Ext,
    /// On wasm: fns of an image that code names as themselves, see `Walk::add_of_image`.
    pub fns_of_image: Vec<FnId>,
    /// There too: what the linker calls, or what code calls by its number.
    pub helpers: Vec<FnId>,
    /// `routines::REPORT`, if anything panics, else `NONE`.
    pub report: CodeRef,
    /// Has the program tables for the unwinder? Only if there is anything to do when something panics.
    pub unwinds: bool,
    /// Only the tables with which the stack can be walked.
    pub walks: bool,
    /// Does it call `intrinsics_::attempt`?
    pub tries: bool,
    /// Do panics go to the core, for the hook and what is caught? Else the program ends without a word.
    pub core_panics: bool,
    /// The object files of static libraries, if `order` had to look into them.
    pub c_files: Vec<crate::objs::File>,
}

impl Order {
    /// The instances of `G::unwind_fns` that such a program needs.
    fn unwind_parts<'a>(&self, g: &'a G) -> impl Iterator<Item = CodeRef> + 'a {
        let for_panics: &[usize] = if self.core_panics {
            &[part::START, part::MESSAGE]
        } else {
            &[]
        };
        let for_unwinding: &[usize] = if self.unwinds {
            &[part::MAIN, part::PERSONALITY]
        } else {
            &[]
        };
        for_panics
            .iter()
            .chain(for_unwinding)
            .map(|&i| g.unwind_fns[i].load(Relaxed))
            .filter(|x| *x != NONE)
            .map(CodeRef::of_instance)
    }
}

/// Which fns of `extern` blocks are referred to.
struct Ext {
    /// Of this crate: one flag for each fn, from the first one of an `extern` block to the last. There may be many fns
    /// and few of these.
    first: FnId,
    used: Vec<bool>,
    /// The imported ones of other crates, in the order of the references: core has some, for `println!`.
    of_others: Vec<FnId>,
}

impl Ext {
    fn new(g: &G) -> Self {
        let is = |f: &FnId| is_extern(g, *f);
        let first = g.own_fns().find(is).unwrap_or(FnId::new(g.fns.len()));
        let n = g.own_fns().rev().find(is).map_or(0, |last| last.behind(first) + 1);
        Ext { first, used: vec![false; n as usize], of_others: vec![] }
    }

    #[inline]
    fn note(&mut self, g: &G, f: FnId) {
        if f < g.base.fns {
            if is_extern(g, f) && !self.of_others.contains(&f) {
                self.of_others.push(f);
            }
        } else if let Some(x) = self.used.get_mut(f.row().wrapping_sub(self.first.row())) {
            *x = true;
        }
    }
}

/// Generic instances and string literals were numbered in whatever order the workers met them.
/// Walks references breadth-first from the ordinary functions: that order is reproducible.
///  `missing`: instances that have no code yet and are to be compiled here: those of an image that do not fit this
/// program, see `pre::ALL`, and fns that `uncalled::find` was wrong about. If there are any the result is of no use,
/// and `compile.rs` calls this again when they are made.
pub fn order<C: Gen>(
    g: &G,
    cgs: &[C],
    batches: &[Batch],
    fnpos: &VArr<FnPlace, FnId>,
    instances: *const Batch,
    missing: &mut Vec<u32>,
    roots: &[CodeRef],
) -> Order {
    let (first_own, first_made) = (g.base.objs as usize, g.nstr1.peek() as usize);
    let code_objects = g.fnobjs.lock().unwrap().0.clone();
    let own_code_objects = code_objects.len();
    let mut w = Walk {
        g,
        fnpos,
        instances,
        buffers: cgs.len(),
        missing,
        first_own,
        first_made,
        followed: 0,
        // In a project others come while this goes on, see `G::code_of_object`.
        code_of: if g.win.no == 0 {
            code_objects.iter().copied().collect()
        } else {
            Default::default()
        },
        seen: vec![false; g.objs.len()],
        o: Order {
            // The list of a project has those of all programs: here come the ones that this one reaches.
            code_objects: if g.win.no == 0 { code_objects } else { vec![] },
            batches: batches.to_vec(),
            batch_of: vec![u32::MAX; g.insts.len()],
            literals: vec![],
            ext: Ext::new(g),
            fns_of_image: vec![],
            helpers: vec![],
            report: CodeRef::NONE,
            unwinds: false,
            walks: false,
            tries: false,
            core_panics: false,
            c_files: vec![],
        },
    };

    // ---- What is in the program anyway.

    for r in roots {
        w.add(*r);
    }

    let mut lates = g.lates.lock().unwrap().clone();
    lates.sort_unstable();
    // Those of other crates only when a static library asks for them.
    let mut exports = if g.has_static.peek() { g.far_exports() } else { vec![] };
    for f in lates {
        if let Where::Instance(i) = fnpos[f].get() {
            if !exports.contains(&f.into()) {
                w.add(CodeRef::of_instance(i));
            }
        }
    }
    // Code that the values of constants point to.
    for i in 0..if g.win.no == 0 { own_code_objects } else { 0 } {
        let (object, code) = w.o.code_objects[i];
        if (object as usize) < first_made {
            w.add(code);
        }
    }
    for s in sections(g) {
        for c in s.members {
            w.reach(g.consts[c].obj.peek() as usize);
        }
        w.follow_objects();
    }
    // Without an image `first_own` is 1: object 0 is none.
    if first_own > 1 {
        for o in first_own..first_made {
            for r in &g.ob(o).relocs {
                if (r.1 as usize) < first_own {
                    w.reach(r.1 as usize);
                }
            }
        }
        w.follow_objects();
    }
    // What assembly defines: only the slots point to it, see `connect_asm_statics`.
    for object in g.asm_statics.lock().unwrap().values() {
        w.reach(*object as usize);
    }
    let wasm = g.target.arch == crate::target::Arch::Wasm32;
    if wasm {
        w.add_helpers(crate::wasmlink::roots(g, None));
    }

    // ---- What the code of each batch refers to. `add` puts instances behind the last one, so this ends when none is
    // new.

    // Bits: which routines of wasm are there with what they call.
    let mut helped = 0u32;
    // What a C library asks for of our exports is only read if there are any.
    let mut asked: Option<crate::objs::Asked> = None;
    let mut parts_for = (false, false);
    let mut next = 0;
    loop {
        if next == w.o.batches.len() {
            if exports.is_empty() {
                break;
            }
            let asked = asked
                .get_or_insert_with(|| crate::objs::Asked::new(g, &native_libs(g, &|_| Some(String::new())).archives));
            for f in externs(g, &w.o, false) {
                asked.add(g, g.link_name(&g.fns[f]));
            }
            for (_, c) in g.cells_here().lock().unwrap().iter() {
                asked.add(g, g.link_name_of(&g.consts[*c]));
            }
            let (now, later) = exports.into_iter().partition(|f| asked.names.contains(g.exported_name(*f)));
            exports = later;
            for f in now {
                match f.get() {
                    Linked::Static(c) => {
                        w.reach(g.consts[c].obj.peek() as usize);
                        w.follow_objects();
                    }
                    Linked::Fn(f) => match fnpos[f].get() {
                        Where::Instance(i) => w.add(CodeRef::of_instance(i)),
                        // Of another crate of the project, and nothing else in this program names it.
                        _ if g.win.no != 0 => w.add(CodeRef::of_fn(f)),
                        _ => {}
                    },
                }
            }
            if next == w.o.batches.len() {
                break;
            }
        }

        let b = w.o.batches[next];
        next += 1;
        if g.unwind {
            let u = cgs[b.worker as usize].unw();
            w.o.unwinds |= u.any(&b);
            for code in u.refs(&b) {
                w.add(code);
            }
        }
        for r in b.relocs(cgs) {
            match r.refers_to() {
                RelocTarget::Code(code) | RelocTarget::Address(code) => w.add(code),
                RelocTarget::Object(o) => {
                    if !w.is_seen(o) {
                        w.reach(o);
                        w.follow_objects();
                    }
                }
                RelocTarget::Routine(k) if wasm => {
                    if k < 32 && helped >> k & 1 == 0 {
                        helped |= 1 << k;
                        w.add_helpers(crate::wasmlink::roots(g, Some(k as usize)));
                    }
                }
                RelocTarget::Routine(ROUTINE_TRY) if g.unwinds => {
                    w.o.tries = true;
                    w.o.unwinds |= g.unwind;
                }
                RelocTarget::Routine(_) => {
                    let report = g.report.load(Relaxed);
                    if w.o.report == CodeRef::NONE && report != NONE {
                        w.o.report = CodeRef::of_instance(report);
                        w.add(w.o.report);
                        w.o.core_panics = true;
                    }
                }
            }
        }
        w.o.core_panics |= w.o.unwinds;
        if parts_for != (w.o.core_panics, w.o.unwinds) {
            parts_for = (w.o.core_panics, w.o.unwinds);
            for code in w.o.unwind_parts(g) {
                w.add(code);
            }
        }
    }

    // Panics that end the program say how they came about too.
    w.o.walks = w.o.core_panics && g.unwinds && !g.unwind && g.loud;
    w.o.c_files = asked.map_or(vec![], |asked| asked.files);
    w.o
}

/// The state of `order`.
struct Walk<'g> {
    g: &'g G,
    fnpos: &'g VArr<FnPlace, FnId>,
    instances: *const Batch,
    /// How many buffers with code this walk knows.
    buffers: usize,
    missing: &'g mut Vec<u32>,
    /// Objects below it are of an image, those from `first_made` on were made for bodies. What is in between is in the
    /// program anyway.
    first_own: usize,
    first_made: usize,
    /// So many of `Order::literals` are done, see `follow_objects`.
    followed: usize,
    code_of: crate::HashMap<u32, CodeRef, Bh>,
    /// By object. Other programs of a project go on making some, see `is_seen`.
    seen: Vec<bool>,
    /// `batch_of` has a place for each instance that there was when the walk began. An object that was there may lead
    /// to one that another program has made since: that is for the next walk, as all in `missing`.
    o: Order,
}

impl Walk<'_> {
    fn add_helpers(&mut self, fns: Vec<FnId>) {
        for f in fns {
            self.add(CodeRef::of_fn(f));
            self.o.helpers.push(f);
        }
    }

    /// Something refers to this code. Most are known by now, or are ordinary fns of the program.
    #[inline]
    fn add(&mut self, code: CodeRef) {
        if let Some(i) = code.as_instance() {
            if self.o.batch_of.get(i as usize).is_none_or(|batch| *batch == u32::MAX) {
                self.add_instance(i);
            }
            return;
        }
        let f = FnId::at(code.bits());
        if self.g.win.no != 0 {
            return self.add_named(f);
        }
        if f >= self.g.base.fns {
            if f.row() < self.fnpos.len() && self.fnpos[f] == FnPlace::UNMADE {
                self.made_late(f);
            }
            self.o.ext.note(self.g, f);
        } else {
            self.add_fn_of_image(f);
        }
    }

    /// In a project: something names fn `f`, which is only declared, or one that the linker calls.
    fn add_named(&mut self, mut f: FnId) {
        let g = self.g;
        if !g.fns[f].has_body() {
            f = g.meant(f).unwrap_or(f);
        }
        if !g.fns[f].has_body() {
            return self.o.ext.note(g, f);
        }
        let i = g.instance(f.into(), t::UNIT, 0);
        // As in `add_of_image`.
        if g.target.arch == crate::target::Arch::Wasm32 {
            self.o.fns_of_image.push(f);
        }
        self.fnpos.set(f, FnPlace::instance(i));
        self.add_instance(i);
    }

    #[inline(never)]
    fn add_instance(&mut self, id: u32) {
        let g = self.g;
        // One of an image may not fit this program, for example as it was made without checks that this one wants. Then
        // there is another one in its place.
        let i = if id < g.base.insts && g.unfit(id) {
            match g.again_of(id) {
                Some(i) => i,
                None => return self.missing.push(id),
            }
        } else {
            id
        };
        // Made during this walk, by `add_of_image`: the next one has room for it.
        if i as usize >= self.o.batch_of.len() {
            return self.missing.push(i);
        }
        if self.o.batch_of[i as usize] == u32::MAX {
            let batch = if g.win.no != 0 {
                // Code in a buffer that came after `cgs` is for the next walk.
                crate::instances::finished(g, i).filter(|b| (b.worker as usize) < self.buffers)
            } else {
                // SAFETY: there is a batch for each instance.
                Some(unsafe { *self.instances.add(i as usize) })
            };
            let Some(batch) = batch else {
                return self.missing.push(i);
            };
            self.o.batch_of[i as usize] = self.o.batches.len() as u32;
            self.o.batches.push(batch);
        }
        self.o.batch_of[id as usize] = self.o.batch_of[i as usize];
    }

    #[inline(never)]
    fn add_fn_of_image(&mut self, f: FnId) {
        let g = self.g;
        // What the image declares may be in this program, or in another image.
        let f = g.meant(f).filter(|_| !g.fns[f].has_body()).unwrap_or(f);
        if f < g.base.fns && g.fns[f].has_body() {
            self.add_of_image(f)
        } else {
            self.o.ext.note(g, f);
        }
    }

    /// Fn `f` of the program, which `uncalled::find` took for one that nobody calls.
    #[cold]
    fn made_late(&mut self, f: FnId) {
        let i = self.g.instance(f.into(), t::UNIT, 0);
        self.fnpos.set(f, FnPlace::instance(i));
        self.g.lates.lock().unwrap().push(f);
        self.missing.push(i);
    }

    /// Fn `f` of an image, which code there names as itself: when that was made it was only declared.
    #[cold]
    fn add_of_image(&mut self, f: FnId) {
        let g = self.g;
        let i = g.plain_fn(f.into()).as_instance().expect("a fn of an image has an instance");
        if i as usize >= self.o.batch_of.len() {
            self.missing.push(i);
            return;
        }
        // `wasmlink` numbers fns in advance.
        if g.target.arch == crate::target::Arch::Wasm32 {
            self.o.fns_of_image.push(f);
        }
        self.fnpos.set(f, FnPlace::instance(i));
        self.add(CodeRef::of_instance(i));
    }

    #[inline]
    fn is_seen(&self, o: usize) -> bool {
        self.seen.get(o).is_some_and(|seen| *seen)
    }
    /// Lists object `o` and all that it points to, but not what is in the program anyway.
    fn reach(&mut self, o: usize) {
        if (self.first_own..self.first_made).contains(&o) || self.is_seen(o) {
            return;
        }
        if o >= self.seen.len() {
            self.seen.resize(self.g.objs.len().max(o + 1), false);
        }
        self.seen[o] = true;
        self.o.literals.push(o);
        let g = self.g;
        for r in &g.ob(o).relocs {
            self.reach(r.1 as usize);
        }
    }

    /// Goes on with the objects that are new in `literals`: adds the code that they stand for, and makes those of an
    /// image fit this program.
    fn follow_objects(&mut self) {
        let g = self.g;
        while self.followed < self.o.literals.len() {
            let o = self.o.literals[self.followed];
            self.followed += 1;
            if o >= self.first_own {
                if let Some(code) = g.code_of_object(o as u32) {
                    self.o.code_objects.push((o as u32, code));
                    self.add(code);
                } else if let Some(&code) = self.code_of.get(&(o as u32)) {
                    self.add(code);
                }
                continue;
            }

            let code = g.old_code(o);
            if code != CodeRef::NONE {
                self.o.code_objects.push((o as u32, code));
                self.add(code);
            }
            if g.ob(o).relocs.iter().any(|r| self.own_static(r.1 as usize).is_some()) {
                let to_own = |r: &(u32, u32, u32)| (r.0, self.own_static(r.1 as usize).unwrap_or(r.1), r.2);
                let relocs = g.ob(o).relocs.iter().map(to_own).collect();
                replace(g, o, g.ob(o).bytes.clone(), relocs);
            }
            // The image was made when the static was only declared: its code reads the address from this object, which
            // so becomes a pointer.
            if let Some(to) = self.own_static(o) {
                replace(g, o, vec![0; g.pw as usize], vec![(0, to, 0)]);
                continue;
            }
            // Else it may be a static of a C library.
            let declared =
                |c: &ConstId| g.consts[*c].import.is_some() && g.consts[*c].val.peek() != crate::attr::AT_BOUND;
            if let Some(c) = g.ob(o).own.filter(|c| declared(c) && g.ob(o).relocs.is_empty()) {
                g.cells_here().lock().unwrap().push((o as u32, c));
            }
        }
    }

    /// The static of this program that object `o` of the image stands for.
    fn own_static(&self, o: usize) -> Option<u32> {
        let g = self.g;
        let c = g.ob(o).own?;
        let to = g.consts[g.meant_static(c)?].obj.peek();
        if (to as usize) < self.first_own {
            fail(g.consts[c].tok, "unsupported: a static that the library declares and has");
        }
        Some(to)
    }
}

/// Gives object `o` of an image other contents.
fn replace(g: &G, o: usize, bytes: Vec<u8>, relocs: Vec<(u32, u32, u32)>) {
    let old = g.ob(o);
    let new = Obj {
        bytes,
        relocs,
        unset: old.unset.clone(),
        align: old.align,
        cst: old.cst,
        var: old.var,
        own: old.own,
        val: old.val,
    };
    g.change_object(o, new);
}

/// A section whose bounds the program asks for: objects that stand for them, `true` for the end, and the statics in it.
pub struct Section {
    name: String,
    bounds: Vec<(u32, bool)>,
    pub members: Vec<ConstId>,
}

impl Section {
    /// The objects of its statics. 0 is none.
    fn objects(&self, g: &G) -> Vec<usize> {
        self.members
            .iter()
            .map(|c| g.consts[*c].obj.peek() as usize)
            .filter(|o| *o != 0)
            .collect()
    }
}

/// Of a program: as `linkme` uses it, statics of several crates are one slice.
pub fn sections(g: &G) -> Vec<Section> {
    use crate::attr::{bound, section_name, BOUND, FIRST, SECTION};
    let firsts = g.firsts.lock().unwrap();
    let mut sections: Vec<Section> = vec![];
    for &(c, _) in firsts.iter().filter(|x| x.1 == BOUND) {
        let k = &g.consts[c];
        let (name, is_end) = bound(g, g.link_name_of(k)).unwrap();
        let i = sections.iter().position(|s| s.name == name).unwrap_or_else(|| {
            sections.push(Section { name, bounds: vec![], members: vec![] });
            sections.len() - 1
        });
        sections[i].bounds.push((k.obj.peek(), is_end));
    }
    // Nobody asks: then it does not matter which static is where.
    if sections.is_empty() {
        return sections;
    }
    for &(c, v) in firsts.iter().filter(|x| x.1 < FIRST && x.1 & SECTION != 0) {
        let name = section_name(g, v & !SECTION);
        if let Some(s) = sections.iter_mut().find(|s| s.name == name) {
            s.members.push(c);
        }
    }
    sections.sort_by(|a, b| a.name.cmp(&b.name));
    // As a linker has them, see `Fx::before_main`.
    for s in &mut sections {
        s.members
            .sort_by_key(|&c| (std::cmp::Reverse(g.crate_of(g.consts[c].module)), c));
    }
    sections
}

// ---- For people and tools ----

/// For `--map` and tools/sizes.py: what is in the program, how large and what refers to what. A line is `c` for code or
/// `o` for data, its number, size, name, and behind a tab numbers of the same kind. The first `own` pieces of code are
/// those of the program.
#[cold]
pub fn show_all<C: Gen>(g: &G, cgs: &[C], o: &Order, fnpos: &VArr<FnPlace, FnId>, own: usize) {
    let mut names = vec![String::from("the program"); o.batches.len()];
    for (i, k) in o.batch_of.iter().enumerate().filter(|x| *x.1 != u32::MAX) {
        let x = g.inst(i);
        names[*k as usize] = match x.f.get() {
            Callable::Closure(c) => {
                let t = g.clos[c].tok;
                format!("{{closure}} {}:{}", g.cut(t).map_or("", |c| c.file.path), g.place(t).0)
            }
            Callable::Fn(f) if f < NBF => format!("made here {}<{}>", f.bits(), g.tyname(x.args)),
            Callable::Fn(f) => g.fn_path(f, &g.tuple_of(x.args)),
        };
    }
    let code_of: crate::HashMap<u32, CodeRef> = o.code_objects.iter().copied().collect();
    // Batches of the program are one behind the other, so that is where its fns are.
    let code = |code: CodeRef| {
        let instance = |i: u32| format!(" c{}", o.batch_of[i as usize]);
        if let Some(i) = code.as_instance() {
            return instance(i);
        }
        let mut f = FnId::at(code.bits());
        if !g.fns[f].has_body() {
            let Some(own) = g.meant(f) else { return String::new() };
            f = own;
        }
        match fnpos[f].get() {
            Where::Batch { batch, .. } => format!(" c{batch}"),
            Where::Instance(i) => instance(i),
            Where::Unmade => String::new(),
        }
    };
    let show = |t: RelocTarget| match t {
        RelocTarget::Object(o) => format!(" o{o}"),
        RelocTarget::Routine(k) => crate::wasmlink::roots(g, Some(k as usize))
            .into_iter()
            .map(|f| code(CodeRef::of_fn(f)))
            .collect(),
        RelocTarget::Code(x) | RelocTarget::Address(x) => code(x),
    };

    for (i, b) in o.batches.iter().enumerate() {
        let unw = cgs[b.worker as usize].unw();
        let for_unwinder = unw.refs(b).filter(|_| o.unwinds).map(RelocTarget::Code);
        let refs: String = b
            .relocs(cgs)
            .iter()
            .map(|r| r.refers_to())
            .chain(for_unwinder)
            .map(show)
            .collect();
        // The first one stands for all of the program.
        let others: String = if i == 0 {
            (1..own).map(|i| format!(" c{i}")).collect()
        } else {
            String::new()
        };
        println!("c{i} {} {}\t{others}{refs}", b.size(), names[i].replace(['\n', '\t'], " "));
    }
    for i in (g.base.objs as usize..g.nstr1.peek() as usize).chain(o.literals.iter().copied()) {
        let x = g.ob(i);
        let its_code = code_of.get(&(i as u32)).map(|t| show(RelocTarget::Code(*t)));
        let refs: String = x.relocs.iter().map(|r| format!(" o{}", r.1)).chain(its_code).collect();
        let name = if let Some(own) = x.own {
            g.name(g.consts[own].name).to_string()
        } else {
            let shown = |b: &u8| if (32..127).contains(b) { *b as char } else { '.' };
            x.bytes.iter().take(40).map(shown).collect()
        };
        println!("o{i} {} {name}\t{refs}", x.bytes.len());
    }
}

/// `MAP=1`: where each fn of the program is, for profiles, as there is no table of symbols. `tools/profile.py` reads
/// it.
#[cold]
fn show_addresses(g: &G, batches: &[Batch], bases: &[usize], batch_of: &[u32], fnpos: &VArr<FnPlace, FnId>) {
    let name = |f: CallableBits, args: Ty| match f.get() {
        Callable::Closure(_) => "closure".to_string(),
        Callable::Fn(f) if f < NBF => format!("made here {}", f.bits()),
        Callable::Fn(f) => g.fn_path(f, &g.tuple_of(args)),
    };
    let show = |at: usize, name: String| eprintln!("MAP {at:x} {name}");
    for (i, b) in batch_of.iter().enumerate() {
        if *b != u32::MAX {
            let x = g.inst(i);
            show(bases[*b as usize], name(x.f, x.args));
        }
    }
    let no_args = g.intern_tuple(&[]);
    for f in g.all(&g.fns) {
        // All 0 is also what fns of other crates have. The first fn of the program is lost with them.
        let is_known = g.fns[f].has_body() && fnpos[f] != FnPlace::in_batch(0, 0);
        let Some((batch, at)) = fnpos[f].batch().filter(|_| is_known) else {
            continue;
        };
        if let Some(b) = batches.get(batch as usize).filter(|b| (b.start..b.end).contains(&at)) {
            show(bases[batch as usize] + (at - b.start) as usize, name(f.into(), no_args));
        }
    }
}

// ---- The memory in which the program is put together ----

/// Where the program is put together: around the code of the first `kept` batches, which one worker made one behind the
/// other and which have no gaps between them, in the room that `Code` keeps in front of its buffer and after it. So the
/// code of a small program is never copied. The rest of that worker's code is put aside: between its instances there
/// may be some of the library's image. Without such batches it is a new place.
pub struct Site {
    pub img: Img,
    kept: usize,
    /// The worker, and its code from byte `aside_from` on.
    worker: u32,
    aside_from: usize,
    aside: Vec<u8>,
}

impl Site {
    pub fn new<C: Gen>(cgs: &[C], batches: &[Batch], bases: &[usize], total: usize, threads: usize) -> Self {
        let first = &batches[0];
        let code = cgs[first.worker as usize].code();
        if first.start == 0 && bases[0] == crate::macho::HEADER_ROOM && total <= code.bytes() {
            let fits_behind = |i: &usize| {
                let (b, before) = (&batches[*i], &batches[*i - 1]);
                b.worker == first.worker && b.start == before.end && bases[*i] == bases[0] + b.start as usize
            };
            let kept = 1 + (1..batches.len()).take_while(fits_behind).count();
            let end = batches[kept - 1].end as usize;
            // Not if more has to be put aside than stays. The code of an image comes behind that of a small program.
            if kept == batches.len() || code.n - end <= end {
                if total > end && total - end < crate::util::HUGE {
                    code.soon_used(end, total);
                }
                return Site {
                    img: Img::new(code.whole(), total),
                    kept,
                    worker: first.worker,
                    aside_from: end,
                    aside: code.cut_tail(end),
                };
            }
        }
        let img = if crate::project::on() {
            image_memory(total)
        } else {
            reserve(total)
        };
        if threads == 1 {
            will_fill(img, total);
        } else {
            all_used(threads, &[(img, total)]);
        }
        Site { img: Img::new(img, total), kept: 0, worker: NONE, aside_from: 0, aside: vec![] }
    }

    /// Copies the code of batch `i` to its place, offset `at`, if it is not there.
    #[inline]
    pub fn copy<C: Gen>(&self, cgs: &[C], b: &Batch, i: usize, at: usize) {
        if i >= self.kept {
            let (start, end) = (b.start as usize, b.end as usize);
            self.img.put(
                at,
                if b.worker == self.worker {
                    &self.aside[start - self.aside_from..end - self.aside_from]
                } else {
                    cgs[b.worker as usize].code().part(start, end)
                },
            );
        }
    }
}

/// `f` for each batch, on several threads. One takes the batches that begin in the next 64 KB: most instances are tiny.
pub fn each_batch(threads: usize, bases: &[usize], f: impl Fn(usize) + Sync) {
    const SHARE: usize = 1 << 16;
    let next = AtomicUsize::new(0);
    let shares = bases.last().map_or(0, |b| b / SHARE + 1);
    crate::par::par(threads.min(shares), |_| loop {
        let k = next.fetch_add(1, Relaxed);
        if k >= shares {
            break;
        }
        let first = bases.partition_point(|b| *b < k * SHARE);
        for i in first..bases.len() {
            if bases[i] >= (k + 1) * SHARE {
                break;
            }
            f(i);
        }
    });
}

// ---- Where everything is ----

/// What a format needs.
pub struct Shape {
    /// Room for its header, in front of the code.
    pub header: usize,
    /// Size of the stub of an imported fn. The stubs begin the `extra` bytes that the format has behind the code.
    pub stub: usize,
    pub extra: usize,
    /// Bytes in front of the data.
    pub data_head: usize,
    pub page: usize,
    /// Size of what stands for a static of which each thread has a copy, 0: nothing does.
    pub descriptor: usize,
    /// The statics of which each thread has a copy, from `thread_statics`.
    pub thread_statics: Vec<usize>,
    /// Size and alignment of what C libraries have for each thread, right in front of the data.
    pub thread_of_c: (usize, usize),
}

/// What the copies of each thread begin with, at `at` in the data. Of `size` bytes `file` are there, the others are
/// zeros.
#[derive(Default)]
pub struct Threads {
    /// Each object, and where its bytes are.
    pub objects: Vec<(usize, usize)>,
    pub at: usize,
    pub file: usize,
    pub size: usize,
    pub align: usize,
    /// Where the descriptors are.
    pub descriptors: usize,
}

impl Threads {
    /// Where the bytes of object `i` are, whose address is `at`.
    #[inline]
    pub fn bytes(&self, i: usize, at: u64) -> usize {
        if self.objects.is_empty() {
            at as usize
        } else {
            self.objects.iter().find(|x| x.0 == i).map_or(at as usize, |x| x.1)
        }
    }
}

/// Where everything goes, as offsets from the start of the image, which is also the file up to `file_end`:
/// ```text
/// header | code of the batches | extra | constants | (page) data | (page) zeros | (page)
///                              ^ extra ^ constants ^           ^ data_end       ^
///                                                constants_end | file_end       memory_end
///                                                       ^ data
/// ```
/// Constants are what nobody writes to and the loader need not fill in: they are in pages with the code.
pub struct Place {
    pub thread: Threads,
    /// The objects that may have an address, but for those that stand for code.
    pub objects: Vec<usize>,
    pub batches: Vec<Batch>,
    /// By batch: where it is.
    pub bases: Vec<usize>,
    pub batch_of: Vec<u32>,
    pub extra: usize,
    pub constants: usize,
    pub constants_end: usize,
    pub data: usize,
    pub data_end: usize,
    pub file_end: usize,
    pub memory_end: usize,
    /// The largest alignment of a static, or 0.
    pub align: usize,
    /// By object: where it is, or a number (see `number`), or 0 if it is left out.
    pub object_at: Vec<u64>,
}

/// In `Place::object_at`: this address is a number, that of something that is nowhere, see `Obj::nowhere`.
const NUMBER: u64 = 1 << 63;
/// With this bit besides, it is that of a copy, from the register that says where those of a thread are.
pub const THREAD: u64 = 1 << 62;

/// Is an address in `Place::object_at` a number, which nobody moves? Whoever asks the object itself makes the image
/// build it.
#[inline(always)]
pub fn number(at: u64) -> Option<u64> {
    if at & NUMBER != 0 {
        Some(at & !NUMBER)
    } else {
        None
    }
}

/// Finds the address of any code.
#[derive(Clone, Copy)]
pub struct CodeAddresses<'a> {
    pub g: &'a G,
    pub batches: &'a [Batch],
    pub bases: &'a [usize],
    pub batch_of: &'a [u32],
    pub fnpos: &'a VArr<FnPlace, FnId>,
    /// Where the stubs of the imports are, and the size of one.
    pub stubs: usize,
    pub stub: usize,
}

impl CodeAddresses<'_> {
    /// Of an imported fn it is that of its stub.
    #[inline]
    pub fn of(&self, code: CodeRef) -> usize {
        if let Some(i) = code.as_instance() {
            return self.of_instance(i);
        }
        let number = FnId::at(code.bits());
        let f = &self.g.fns[number];
        if let Some(own) = self.g.meant(number) {
            return self.of(CodeRef::of_fn(own));
        }
        if !f.has_body() {
            return self.stubs + self.g.number_of(number) * self.stub;
        }
        match self.fnpos[number].get() {
            Where::Batch { batch, at } => {
                self.bases[batch as usize] + (at - self.batches[batch as usize].start) as usize
            }
            Where::Instance(i) => self.of_instance(i),
            Where::Unmade => unreachable!("a fn that is called has code"),
        }
    }

    #[inline]
    fn of_instance(&self, i: u32) -> usize {
        self.bases[self.batch_of[i as usize] as usize]
    }

    /// Code that only fns nobody calls take the address of is not there.
    fn is_there(&self, code: CodeRef) -> bool {
        match code.as_instance() {
            Some(i) => self.batch_of[i as usize] != u32::MAX,
            None => self.fnpos[FnId::at(code.bits())] != FnPlace::UNMADE,
        }
    }
}

/// With `-Z layout-seed=N`, for timings: some bytes in front of each batch, less than a line of the cache, others for
/// each N. The code is the same and in the same order, only elsewhere: how fast a program is must not be judged by one
/// place of its code. Then each fn is a batch of its own. Without a seed there are none.
struct Gaps {
    state: Option<u64>,
    /// Where instructions may begin.
    step: usize,
}

impl Gaps {
    fn new(g: &G) -> Self {
        let step = if g.target.arch == crate::target::Arch::Arm64 {
            4
        } else {
            1
        };
        Gaps { state: g.layout, step }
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

/// Large and all zeros: takes no room in the file.
pub fn is_large_zero(o: &Obj) -> bool {
    o.bytes.len() >= 4096 && o.relocs.is_empty() && o.bytes.chunks(64).all(|c| c.iter().fold(0, |a, b| a | b) == 0)
}

/// Pairs of a constant and the first one that is equal to it. They are one object: programs compare addresses of some,
/// such as those of `RawWakerVTable`s. Large ones are not looked at.
pub fn equal_constants(g: &G, objects: impl Iterator<Item = usize>) -> Vec<(usize, usize)> {
    use std::{collections::hash_map::Entry, hash::BuildHasher};
    let mut equal = vec![];
    let mut seen = crate::HashMap::<u64, usize, Bh>::default();
    for i in objects {
        let o = g.ob(i);
        if !o.val || o.var || o.own.is_some() || o.bytes.is_empty() || o.bytes.len() > 256 {
            continue;
        }
        match seen.entry(Bh::default().hash_one((&o.bytes, &o.relocs, o.align))) {
            Entry::Occupied(e) => {
                let x = g.ob(*e.get());
                if (&x.bytes, &x.relocs, x.align, &x.unset) == (&o.bytes, &o.relocs, o.align, &o.unset) {
                    equal.push((i, *e.get()));
                }
            }
            Entry::Vacant(e) => {
                e.insert(i);
            }
        }
    }
    equal
}

/// The statics of the program of which each thread has a copy.
pub fn thread_statics(g: &G, o: &Order) -> Vec<usize> {
    (g.base.objs as usize..g.nstr1.peek() as usize)
        .chain(o.literals.iter().copied())
        .filter(|i| {
            let o = g.ob(*i);
            o.own.is_some_and(|own| g.consts[own].tls) && !o.bytes.is_empty()
        })
        .collect()
}

/// The largest alignment of these objects, or 0.
pub fn largest_align(g: &G, objects: &[usize]) -> usize {
    objects.iter().map(|i| g.ob(*i).align as usize).fold(0, usize::max)
}

/// Places the statics of which threads have copies at the start of the data, which has grown to `data_end`, behind
/// those of C libraries.
#[cold]
fn place_thread_statics(
    g: &G,
    mut statics: Vec<usize>,
    (size, align): (usize, usize),
    descriptor: usize,
    data_end: &mut usize,
    object_at: &mut [u64],
) -> Threads {
    // Zeros come last: they need not be in the file. In Mach-O they are, as `macho.rs` has no section for them.
    let is_blank = |i: usize| descriptor == 0 && g.ob(i).relocs.is_empty() && g.ob(i).bytes.iter().all(|b| *b == 0);
    statics.sort_by_key(|i| is_blank(*i));
    let align = largest_align(g, &statics).max(align).max(8);
    if size == 0 {
        *data_end = align_up(*data_end, align);
    }
    let mut t = Threads { objects: vec![], at: *data_end - size, file: size, size, align, descriptors: 0 };
    for i in statics {
        let o = g.ob(i);
        t.size = align_up(t.size, o.align as usize);
        t.objects.push((i, t.at + t.size));
        t.size += o.bytes.len();
        if !is_blank(i) {
            t.file = t.size;
        }
    }
    *data_end = t.at + t.file;

    if descriptor != 0 {
        // Code calls a fn in the descriptor (a fn, a key and where the copy is among those of a thread) for the
        // address.
        if !t.objects.is_empty() {
            *data_end = align_up(*data_end, 8);
            t.descriptors = *data_end;
            for x in &t.objects {
                object_at[x.0] = *data_end as u64;
                *data_end += descriptor;
            }
        }
    } else {
        // Those of the program itself end where that register points to, so these are below 0.
        let end = align_up(t.size, align);
        for x in &t.objects {
            object_at[x.0] = NUMBER | THREAD | (x.1 - t.at).wrapping_sub(end) as u32 as u64;
        }
    }
    t
}

/// Gives everything its place. Objects come in the order of the source, then in that of their first use: those of
/// bodies were numbered in whatever order the workers met them. That makes the output reproducible and drops those
/// used only by dead code.
pub fn place(g: &G, o: Order, code_objects: &[(u32, CodeRef)], fnpos: &VArr<FnPlace, FnId>, shape: Shape) -> Place {
    // `object_at` of what gets its address only later, so that it is left out until then.
    const LATER: u64 = 1;

    let first_made = g.nstr1.peek() as usize;
    let own = g.base.objs as usize..first_made;
    let Order { batches, literals, batch_of, .. } = o;
    let object = |i: usize| g.ob(i);

    // ---- Code.

    let mut bases = Vec::with_capacity(batches.len());
    let mut at = shape.header;
    let mut gaps = Gaps::new(g);
    for b in &batches {
        at = crate::nudge::next(at + gaps.next(), b.fit);
        bases.push(at);
        at += b.size();
    }
    if std::env::var_os("MAP").is_some() {
        show_addresses(g, &batches, &bases, &batch_of, fnpos);
    }
    let extra = at;
    at += shape.extra;

    let mut object_at = vec![0u64; g.objs.len()];
    let code = CodeAddresses {
        g,
        batches: &batches,
        bases: &bases,
        batch_of: &batch_of,
        fnpos,
        stubs: extra,
        stub: shape.stub,
    };
    for &(object, c) in code_objects {
        if code.is_there(c) {
            object_at[object as usize] = code.of(c) as u64;
        }
    }

    // ---- Constants: immutable byte strings without pointers, which are there with the code.

    let equal = equal_constants(g, own.clone().chain(literals.iter().copied()));
    for x in &equal {
        object_at[x.0] = LATER;
    }
    let sections = sections(g);
    for s in &sections {
        for i in s.objects(g).into_iter().chain(s.bounds.iter().map(|b| b.0 as usize)) {
            object_at[i] = LATER;
        }
    }
    let constants = at;
    // `static`s must stay addressable in data that can be written to.
    let is_static = |i: usize| {
        if own.contains(&i) {
            i >= g.nstr0.peek() as usize
        } else {
            object(i).var
        }
    };
    for i in own.clone().chain(literals.iter().copied()) {
        if object_at[i] != 0 {
            continue;
        }
        let o = object(i);
        if o.nowhere() {
            object_at[i] = NUMBER | o.align as u64;
        } else if o.align == 1 && o.relocs.is_empty() && !is_static(i) {
            object_at[i] = at as u64;
            at += o.bytes.len();
        }
    }
    let constants_end = at;

    // ---- Data: what each thread has a copy of, the sections that somebody asks for, the rest.

    let data = align_up(at, shape.page);
    let mut at = data + shape.data_head;
    let thread = if shape.thread_statics.is_empty() && shape.thread_of_c.0 == 0 {
        Threads::default()
    } else {
        place_thread_statics(g, shape.thread_statics, shape.thread_of_c, shape.descriptor, &mut at, &mut object_at)
    };
    let mut align = thread.align;
    for s in &sections {
        let members = s.objects(g);
        let section_align = largest_align(g, &members).max(8);
        align = align.max(section_align);
        at = align_up(at, section_align);
        let start = at;
        // One behind the other, as they are a slice: no further apart than their type asks for.
        for i in members {
            at = align_up(at, object(i).align.max(1) as usize);
            object_at[i] = at as u64;
            at += object(i).bytes.len();
        }
        for &(bound, is_end) in &s.bounds {
            object_at[bound as usize] = if is_end { at } else { start } as u64;
        }
    }
    let mut zeros = vec![];
    for i in own.clone().chain(literals.iter().copied()) {
        if object_at[i] != 0 {
            continue;
        }
        let o = object(i);
        if (own.contains(&i) || o.var) && is_large_zero(o) {
            zeros.push(i);
            continue;
        }
        align = align.max(o.align as usize);
        at = align_up(at, o.align.max(8) as usize);
        object_at[i] = at as u64;
        at += o.bytes.len();
    }
    let data_end = at;

    // ---- Zeros, which are not in the file.

    let file_end = align_up(at, shape.page);
    let mut at = file_end;
    for &i in &zeros {
        let o = object(i);
        align = align.max(o.align as usize);
        at = align_up(at, o.align.max(16) as usize);
        object_at[i] = at as u64;
        at += o.bytes.len();
    }

    for &(i, first) in &equal {
        object_at[i] = object_at[first];
    }
    let mut objects = literals;
    objects.extend(own);
    Place {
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
        memory_end: align_up(at, shape.page),
        align,
        object_at,
    }
}
