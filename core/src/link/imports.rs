//! What a program imports: fns and statics from `extern` blocks, and what the code around it needs of libc.
use super::*;

/// Where a name from an `extern` block is declared, if it is, and what stands for it in code.
pub struct ExternName {
    pub declared: Option<u32>,
    pub targets: Vec<RelocTarget>,
}
#[cold]
pub fn extern_name_places(g: &G, name: &str) -> ExternName {
    let mut found = ExternName { declared: None, targets: vec![] };
    // Those of this crate last: the last one tells the place.
    for f in g.all(&g.fns).filter(|&f| is_extern(g, f) && g.link_name(&g.fns[f]) == name) {
        found.declared = Some(g.fns[f].sig - 1);
        found.targets.push(RelocTarget::Code(CodeRef::of_fn(f)));
    }
    for (object, c) in g.cells_here().lock().unwrap().iter() {
        if g.link_name_of(&g.consts[*c]) == name {
            found.declared = Some(g.consts[*c].tok - 1);
            found.targets.push(RelocTarget::Object(*object as usize));
        }
    }
    found
}

/// The address of fn or static `f` of ours, an export that a C library asks for.
pub fn own_address(
    g: &G,
    f: LinkedBits,
    fnpos: &VArr<FnPlace, FnId>,
    code: &dyn Fn(CodeRef) -> usize,
    object_at: &[ObjectAt],
) -> i64 {
    let at = match f.get() {
        Linked::Static(c) => {
            let at = object_at[g.consts[c].obj.peek() as usize];
            at.number().map_or_else(|| at.offset(), |n| n as usize)
        }
        // Of another crate, and never made for this program.
        Linked::Fn(f) if f < g.base.fns && fnpos[f].batch().is_some() => 0,
        Linked::Fn(f) => code(CodeRef::of_fn(f)),
    };
    if at == 0 {
        crate::fail::unsupported(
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

/// Which fns of `extern` blocks are referred to.
pub(super) struct Ext {
    /// Of this crate: one flag for each fn, from the first one of an `extern` block to the last. There may be many fns
    /// and few of these.
    first: FnId,
    used: Vec<bool>,
    /// The imported ones of other crates, in the order of the references: core has some, for `println!`.
    of_others: Vec<FnId>,
}

impl Ext {
    pub(super) fn new(g: &G) -> Self {
        let is = |f: &FnId| is_extern(g, *f);
        let first = g.own_fns().find(is).unwrap_or(FnId::new(g.fns.len()));
        let n = g.own_fns().rev().find(is).map_or(0, |last| last.behind(first) + 1);
        Ext { first, used: vec![false; n as usize], of_others: vec![] }
    }

    #[inline]
    pub(super) fn note(&mut self, g: &G, f: FnId) {
        if f < g.base.fns {
            if is_extern(g, f) && !self.of_others.contains(&f) {
                self.of_others.push(f);
            }
        } else if let Some(x) = self.used.get_mut(f.row().wrapping_sub(self.first.row())) {
            *x = true;
        }
    }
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
}
/// By declared fn: the number of its import in this program.
#[derive(Default)]
pub struct Numbers(crate::HashMap<FnId, u32, Bh>);
impl Numbers {
    pub fn of(&self, f: FnId) -> usize {
        self.0.get(&f).copied().unwrap_or(0) as usize
    }
}

/// The names of the imported fns, the number of `exit`, and which name each fn has.
pub fn imports<'g>(g: &'g G, externs: &[FnId]) -> (Vec<&'g str>, usize, Numbers) {
    let mut numbers = Numbers::default();
    let mut names = vec![];
    for &f in externs {
        let name = g.link_name(&g.fns[f]);
        if let Some(main) = g.main.peek().filter(|_| name == "main" && !g.feat(Feature::NoMain)) {
            fail(g.fns[main].sig - 1, "entry symbol `main` declared multiple times");
        }
        let n = number_in(&mut names, name) as u32;
        numbers.0.insert(f, n);
    }
    let exit = number_in(&mut names, "exit");
    (names, exit, numbers)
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
        let report = o.report?;
        let table = crate::places::Table::new(g, cgs, &o.batches)?;
        Some(Panics {
            table,
            write: number_in(names, "write"),
            abort: number_in(names, "abort"),
            report,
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
fn exists(g: &G, module: ModId, name: &str) -> bool {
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
