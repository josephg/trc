//! Compiles a whole project in one process: libraries, macros, build scripts and programs, from a plan of all calls.
//! docs/design/engine.md; how the crates share the tables is in shared.rs.
//!
//! `DERUST_TREE` names a file with one call a line, its arguments parted by 0x1f, each crate after those it needs; an
//! argument that begins with 0x1e is a variable of the environment, one with 0x1d the directory. All are libraries;
//! the program is the call itself. `DERUST_WORLD` names a file with a whole build: each line begins with `L` for a
//! library, `P` for a program or `R` for one to run (a build script), and which lines have to be done before it.
use crate::{
    drive::{self, Job, Stop},
    glob::*,
    image::{self, Free, Image},
    load::{self, Libs},
    opts, par, pm,
    shared::{self, Lists, One, Sees, Window},
    util,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock};

/// Is this process one for a project?
static ON: AtomicBool = AtomicBool::new(false);
#[inline]
pub fn on() -> bool {
    ON.load(Relaxed)
}
/// Will this process build again?
static STAYS: AtomicBool = AtomicBool::new(false);
pub fn stays() -> bool {
    STAYS.load(Relaxed)
}
/// What a crate is compiled with besides its options: variables of the environment, and the directory that paths begin
/// in.
#[derive(Default)]
pub struct Env {
    pub vars: HashMap<String, String>,
    pub dir: String,
}
impl G {
    /// The variable `n` of the environment, as this crate has it.
    pub fn var(&self, n: &str) -> Option<String> {
        match self.env {
            None => std::env::var(n).ok(),
            Some(e) => match e.vars.get(n) {
                Some(v) => Some(v.clone()),
                None if n.starts_with("CARGO_") && n != "CARGO_HOME" || n == "OUT_DIR" => None,
                None => std::env::var(n).ok(),
            },
        }
    }
    /// All of them.
    pub fn vars(&self) -> Vec<(String, String)> {
        match self.env {
            None => std::env::vars_os()
                .filter_map(|(n, v)| Some((n.into_string().ok()?, v.into_string().ok()?)))
                .collect(),
            Some(e) => e.vars.iter().map(|(n, v)| (n.clone(), v.clone())).collect(),
        }
    }
    /// The directory that relative paths begin in.
    pub fn dir(&self) -> String {
        match self.env {
            Some(e) if !e.dir.is_empty() => e.dir.clone(),
            _ => std::env::current_dir().map_or(String::new(), |d| d.to_string_lossy().into_owned()),
        }
    }
}
/// Where file `p` of a crate with `env` is.
pub fn real(env: Option<&Env>, p: &str) -> std::path::PathBuf {
    match env {
        Some(e) => std::path::Path::new(&e.dir).join(p),
        None => p.into(),
    }
}

impl Left {
    /// There are more places at which a scope of macros begins, in the text of a file. While this and the next one run
    /// nothing else may.
    pub fn more_scopes(&'static self, l: &[(u32, u32)]) {
        let at = &raw const self.log.0 as *mut &'static [(u32, u32)];
        unsafe { at.write([self.log.0, l].concat().leak()) };
    }
    /// Another stretch of source.
    pub fn more_files(&'static self, c: &'static load::Cut) {
        if let Some(l) = &self.files {
            unsafe { (&raw const **l as *mut Libs).write(l.and(c)) };
        }
    }
}
impl G {
    /// Does machine code know on which line it was? For what a panic says, or with `-g`.
    pub fn lines_wanted(&self) -> bool {
        self.lines || self.loud
    }
    /// What the crate has left that has the token at `q`, if it is another one of this project.
    #[inline]
    pub fn left_by(&self, q: u32) -> Option<&'static Left> {
        if self.win.no == 0 {
            return None;
        }
        match self.crate_of_token(q) {
            no if no == self.win.no => None,
            no => left(no),
        }
    }
    /// The calls in bodies that were expanded to find the items they make, of the crate with the token at `p`.
    #[inline]
    pub fn made_near(&self, p: u32) -> &[(u32, u32, u32)] {
        if self.win.no == 0 || self.mine(p) {
            return &self.mac.made;
        }
        match self.left_by(p) {
            Some(l) => &l.made,
            None => GROUND.get().map_or(&[], |g| &g.mac.made),
        }
    }
    /// The space that expansions made for this crate have, from .. to.
    pub fn expansions(&self) -> Vec<(u32, u32)> {
        let end = self.mac.xnext.0.load(Relaxed) as u32;
        if self.win.no == 0 {
            return if end > self.base.xtok {
                vec![(self.base.xtok, end)]
            } else {
                vec![]
            };
        }
        let mut l: Vec<(u32, u32)> = vec![];
        for i in self.base.xtok >> shared::PIECE..end.div_ceil(1 << shared::PIECE) {
            let (s, e) = (i << shared::PIECE, (i + 1) << shared::PIECE);
            if shared::crate_of_piece(s) != self.win.no {
                continue;
            }
            match l.last_mut() {
                Some(x) if x.1 == s => x.1 = e,
                _ => l.push((s, e)),
            }
        }
        l
    }
}

/// What a crate leaves for those that need it, besides its rows in the tables.
pub struct Left {
    krate: image::Crate,
    exports: Vec<(u32, u32)>,
    firsts: Vec<(u32, u32)>,
    ctors: Vec<(Def, u32)>,
    oimpls: Vec<u32>,
    kdefs: Vec<(u32, u32)>,
    binders: Vec<(Bound, u32)>,
    pub log: (&'static [(u32, u32)], &'static [(u32, u32)]),
    pub made: Vec<(u32, u32, u32)>,
    renamed: Vec<(u32, u32)>,
    pub files: Option<One<Libs>>,
    pub by_trait: Vec<(u32, u32)>,
    /// Names that this crate gives to macros that are programs.
    pub foreign: Vec<u32>,
    /// Can one be led to such macros from here?
    pub macros: bool,
    /// Fns and statics that are only declared, see `G::connect`.
    pub declared: [Vec<u32>; 2],
    /// The ends of its fns and constants when all was declared: bodies bring more.
    pub ends: [u32; 2],
    /// Fns that have come with edits since then.
    pub later: Mutex<Vec<u32>>,
    /// Its trait aliases.
    pub aliases: Vec<u32>,
    /// Names of types, aliases and traits with lifetimes.
    pub long: Vec<u32>,
    flags: [bool; 8],
}
static LEFT: [OnceLock<Left>; shared::CRATES] = [const { OnceLock::new() }; shared::CRATES];
pub fn left(no: u16) -> Option<&'static Left> {
    LEFT[no as usize].get()
}
/// All that the compiler knows of a crate that is read.
static CRATE: [OnceLock<&'static G>; shared::CRATES] = [const { OnceLock::new() }; shared::CRATES];
/// All that is known of the crate with window `no`, which has been read.
pub fn table_of(no: u16) -> &'static G {
    CRATE[no as usize].get().expect("a crate that is not there yet")
}
/// An empty crate that stands on the library: all others begin with what it has.
static GROUND: OnceLock<&'static G> = OnceLock::new();
unsafe impl Sync for Left {}
unsafe impl Send for Left {}

fn flags(g: &G) -> [bool; 8] {
    [
        *g.dr,
        *g.hc,
        *g.adtb,
        *g.mayd,
        image::externs(g),
        g.packed.load(Relaxed),
        g.owned.load(Relaxed),
        g.aliased.load(Relaxed),
    ]
}
/// The tables with windows, each with its number.
macro_rules! windowed {
    ($m:ident) => {
        $m! { 1 modules 2 globs 3 adts 4 variants 5 fields 6 fns 7 consts 8 aliases 9 traits 10 atys 11 titems 12 timpls
        13 iitems 14 bounds 15 cands 16 lib_impls }
    };
}
/// Gives back the memory of these rows in all tables.
pub fn clear_rows(g: &G, (a, b): (u32, u32)) {
    fn one<T: Copy>(v: &util::VArr<T>, a: u32, b: u32) {
        util::clear(v.spot(a as usize), (b - a) as usize * std::mem::size_of::<T>());
    }
    macro_rules! clear { ($($n:literal $f:ident)*) => { $(one(&g.$f, a, b);)* } }
    windowed! { clear }
    one(&g.gbodies, a, b);
    one(&g.kbodies, a, b);
    one(&g.mac.defs, a, b);
    one(&g.mac.list, a, b);
    one(&g.mac.scopes, a, b);
}
/// The end of the rows that are given out.
pub fn last_row() -> u32 {
    NEXT.lock().unwrap().0 as u32
}
/// The crate with window `no`, if it was ever read.
pub fn version(no: u16) -> Option<&'static G> {
    CRATE[no as usize].get().copied()
}
/// Drops the lists that version `no` of a crate has for itself, and what it has left for others.
/// # Safety
/// Only once, and nobody may ask for it again. When a thread drops an `Fx` that it has kept for this version, that
/// still looks at some plain values in `G` and at what all share: so the memory of `G` itself stays as it is, and no
/// other one gets its address.
pub unsafe fn drop_version(no: u16) {
    if let Some(l) = LEFT[no as usize].get() {
        std::ptr::drop_in_place(&raw const *l as *mut Left);
    }
    if let Some(g) = CRATE[no as usize].get() {
        let p = &raw const **g as *mut G;
        // An `X` in such an `Fx` gives back its space through this.
        std::ptr::drop_in_place(&raw mut **(*p).mac);
        std::ptr::drop_in_place(p);
    }
}
/// The rows that crates have filled, those of the library too.
pub fn filled_rows() -> Vec<(u32, u32)> {
    let last = NEXT.lock().unwrap().1 as u16;
    let mut l = vec![(0, GROUND.get().map_or(0, |g| longest(g) as u32))];
    for no in 1..last {
        let a = shared::crate_window(no).rows.0;
        l.push((a, (a + shared::rows_used(no) as u32).max(a)));
    }
    l
}
/// The ground is there: nothing is added to what it has.
fn settle(g: &'static G) {
    macro_rules! lens { ($($n:literal $f:ident)*) => { $(shared::set_ground_len($n, g.$f.len());)* } }
    windowed! { lens }
    shared::set_ground_len(17, g.mac.defs.len());
    shared::set_ground_len(18, g.mac.list.len());
    shared::set_ground_len(19, g.mac.scopes.len());
    // Each piece of the space for expansions has one owner.
    let next = &g.mac.xnext.0;
    next.store(next.load(Relaxed).next_multiple_of(1 << shared::PIECE), Relaxed);
    let _ = GROUND.set(g);
}
/// How many rows the longest table of the ground has.
fn longest(g: &G) -> usize {
    let mut n = g.mac.defs.len().max(g.mac.scopes.len());
    macro_rules! lens { ($($n:literal $f:ident)*) => { $(n = n.max(g.$f.len());)* } }
    windowed! { lens }
    n
}

/// Gives `new`, which nobody else has yet, its part of the tables of the project.
pub fn tables(old: &G, new: &mut G) {
    let w = new.win;
    w.claim();
    macro_rules! own { ($($n:literal $f:ident)*) => { $(new.$f = w.of(&old.$f, $n);)* } }
    windowed! { own }
    new.mac.defs = w.of(&old.mac.defs, 17);
    new.mac.list = w.of(&old.mac.list, 18);
    new.mac.scopes = w.of(&old.mac.scopes, 19);
    new.mac.paths = old.mac.paths.shared();
    (new.mac.xnext, new.mac.text) = (old.mac.xnext, old.mac.text);
    macro_rules! same { ($($f:ident)*) => { $(new.$f = old.$f.shared();)* } }
    same! { tys tylist gp lay appoff offs lxi lxs shapes clos tsym patsym insts pbatch kinsts objs gbodies kbodies type_at
    arena made calls objcode }
    new.lists = old.lists;
    // Lists by kinds of types are not kept yet when crates come side by side: long lists are read from end to end.
    new.crowds.limits = (u32::MAX, u32::MAX);
}

/// The symbols, which the lexer needs first.
pub fn symbols(old: &G, new: &G) {
    let mine = new.syms.get_mut();
    let (strict, e15, e24) = (mine.strict, mine.e15, mine.e24);
    *mine = old.syms.for_other();
    mine.text_at(&new.mac.text.0, new.src, strict);
    (mine.e15, mine.e24) = (e15, e24);
}

/// Puts what the library and the crates below have for others where the compiler looks for it.
pub fn enter(old: &G, new: &G, base: &Image) {
    base.load_code(new);
    new.old.get_mut().share(&old.old);
    let sees = &new.sees.list;
    let w = new.win.no;
    let below = || {
        sees.iter()
            .filter(|c| **c != w)
            .map(|c| LEFT[*c as usize].get().expect("a crate below is not done"))
    };
    new.names.get_mut().stand_among(
        &old.names,
        Route {
            own: w,
            lists: old.lists.unwrap(),
            tys: old.tys.shared(),
            roots: below()
                .map(|l| NameSlot {
                    key: l.krate.dollar as u64 + 1,
                    ty: mkdef(d::MOD, l.krate.root),
                    tvis: 0,
                    val: 0,
                    vvis: 0,
                })
                .collect(),
            sees: sees.iter().copied().filter(|c| *c != w).collect(),
        },
    );
    *new.core.get_mut() = *old.core;
    *new.prel.get_mut() = *old.prel;
    *new.lang.get_mut() = *old.lang;
    let mut f = flags(old);
    f[4] = *old.has_externs;
    for l in below() {
        f.iter_mut().zip(l.flags).for_each(|(a, b)| *a |= b);
    }
    (*new.dr.get_mut(), *new.hc.get_mut(), *new.adtb.get_mut(), *new.has_externs.get_mut()) = (f[0], f[1], f[2], f[4]);
    *new.mayd.get_mut() |= f[3];
    new.packed.store(f[5], Relaxed);
    new.owned.store(f[6], Relaxed);
    new.aliased.store(f[7], Relaxed);
    *new.mac.core.get_mut() = *old.mac.core;
    *new.mac.procs.get_mut() = *old.mac.procs;
    macro_rules! merge { ($($f:ident)*) => { $({
        let mut l = new.$f.lock().unwrap();
        l.extend(old.$f.lock().unwrap().iter().copied());
        l.extend(below().flat_map(|x| x.$f.iter().copied()));
    })* } }
    merge! { exports firsts oimpls kdefs binders }
    let mut ctors = new.ctors.lock().unwrap();
    ctors.extend(old.ctors.lock().unwrap().iter().map(|(a, b)| (*a, *b)));
    ctors.extend(below().flat_map(|x| x.ctors.iter().copied()));
    drop(ctors);
    new.mac.logs.get_mut().extend(old.mac.logs.iter().copied());
    let renamed = new.mac.renamed.get_mut();
    renamed.extend(old.mac.renamed.iter().copied());
    renamed.extend(below().flat_map(|x| x.renamed.iter().copied()));
    new.files.old.get_mut().extend(old.files.old.iter().copied());
    new.files.others.get_mut().extend(below().filter_map(|x| x.files));
    let crates = new.crates.get_mut();
    crates.extend(old.crates[..old.crates.len() - 1].iter().cloned());
    crates.extend(below().map(|x| x.krate.clone()));
}

/// `g` is a crate of a project that has been read.
pub fn begun(g: &'static G) {
    let _ = CRATE[g.win.no as usize].set(g);
}
/// The signatures of a library are known, and its macros: from now on others may use it.
pub fn finish(g: &'static G, id: u64) {
    if g.win.no == 0 {
        return settle(g);
    }
    image::leave(g, id);
    let no = g.win.no;
    let own = |i: u32| shared::crate_of_row(i) == no;
    let of = |x: u32| own(x & !crate::attr::OWN);
    let l = Left {
        krate: g.crates.last().unwrap().clone(),
        exports: g.exports.lock().unwrap().iter().filter(|x| of(x.0)).copied().collect(),
        firsts: g.firsts.lock().unwrap().iter().filter(|x| own(x.0)).copied().collect(),
        ctors: g
            .ctors
            .lock()
            .unwrap()
            .iter()
            .filter(|x| own(*x.1))
            .map(|(a, b)| (*a, *b))
            .collect(),
        oimpls: g.oimpls.lock().unwrap().iter().filter(|x| own(**x)).copied().collect(),
        kdefs: g.kdefs.lock().unwrap().iter().filter(|x| own(x.0)).copied().collect(),
        binders: g.binders.lock().unwrap().iter().filter(|x| g.mine(x.1)).copied().collect(),
        log: g.mac.logs.last().copied().unwrap(),
        made: g.mac.made.clone(),
        renamed: g.mac.renamed.iter().filter(|x| x.1 == *g.root).copied().collect(),
        files: g.files.old.last().copied().filter(|l| g.mine(l.first())),
        macros: *g.mac.procs,
        ends: [g.fns.len() as u32, g.consts.len() as u32],
        later: Default::default(),
        declared: g.own_declared(),
        aliases: (g.base.traits..g.traits.len() as u32)
            .filter(|t| g.traits[*t as usize].is_alias())
            .collect(),
        long: crate::life::long_names(g, true),
        foreign: g.names.new_ones().filter_map(|e| crate::order::foreign(g, e)).collect(),
        by_trait: shared::by_trait(g, g.base.timpls as usize, g.timpls.len()),
        flags: flags(g),
    };
    shared::publish_names(no, g.names.memory());
    begun(g);
    let _ = LEFT[no as usize].set(l);
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lib,
    Program,
    /// A program to run, for what it writes.
    Run,
}
struct Call {
    o: opts::Opts,
    env: &'static Env,
    kind: Kind,
    /// Which calls have to be done before.
    needs: Vec<usize>,
    /// Does it want debug information?
    debug: bool,
    /// Of `Run`: the program and its arguments.
    words: Vec<String>,
}

fn calls(path: &str, world: bool) -> Vec<Call> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    // What one call says of directories holds for all: the paths in them are unlike anyway.
    let mut dirs = std::mem::take(&mut *image::DIRS.lock().unwrap());
    let l = text
        .lines()
        .map(|l| {
            let c = call(l.split('\x1f'), world);
            for d in std::mem::take(&mut *image::DIRS.lock().unwrap()) {
                if !dirs.contains(&d) {
                    dirs.push(d);
                }
            }
            c
        })
        .collect();
    *image::DIRS.lock().unwrap() = dirs;
    l
}
fn call<'a>(mut parts: impl Iterator<Item = &'a str>, world: bool) -> Call {
    let (mut kind, mut needs) = (Kind::Lib, vec![]);
    if world {
        kind = match parts.next() {
            Some("L") => Kind::Lib,
            Some("R") => Kind::Run,
            _ => Kind::Program,
        };
        needs = parts.next().unwrap_or("").split(' ').filter_map(|n| n.parse().ok()).collect();
    }
    let (mut env, mut words) = (Env::default(), vec![]);
    for a in parts {
        match a.chars().next() {
            Some('\x1e') => env.vars.extend(a[1..].split_once('=').map(|x| (x.0.into(), x.1.into()))),
            Some('\x1d') => env.dir = a[1..].into(),
            _ => words.push(a.to_string()),
        }
    }
    let args = if kind == Kind::Run {
        vec!["x.rs".to_string()]
    } else {
        words.clone()
    };
    let o = opts::parse(args.leak());
    Call { debug: o.lines, o, env: Box::leak(Box::new(env)), kind, needs, words }
}

/// The same for what call `c` may read: the package, without what has programs of its own.
fn text_of(c: &Call) -> usize {
    let root = real(Some(c.env), &c.o.input);
    let Some(dir) = root.parent() else { return 0 };
    let around = match c.env.vars.get("CARGO_MANIFEST_DIR").map(std::path::Path::new) {
        Some(m) if dir != m && dir.starts_with(m) => std::fs::read_dir(m)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p != dir && p.is_dir())
            .filter(|p| {
                !p.file_name()
                    .is_some_and(|n| ["tests", "benches", "examples", "target", ".git"].iter().any(|x| n == *x))
            })
            .map(|p| text_in(&p))
            .sum(),
        _ => 0,
    };
    let made = c.env.vars.get("OUT_DIR").map_or(0, |d| text_in(std::path::Path::new(d)));
    text_in(dir) + around + made
}
/// Bytes of all `.rs` files in and below `dir`.
fn text_in(dir: &std::path::Path) -> usize {
    let Ok(l) = std::fs::read_dir(dir) else { return 0 };
    l.flatten()
        .map(|e| {
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => {
                    if p.file_name().is_some_and(|n| n == "target" || n == ".git") {
                        0
                    } else {
                        text_in(&p)
                    }
                }
                _ if p.extension().is_some_and(|x| x == "rs") => {
                    std::fs::metadata(&p).map_or(0, |m| m.len() as usize) + 2 * load::PAD + 4096
                }
                _ => 0,
            }
        })
        .sum()
}
/// As often may a crate be read again, because something it needs was found too late.
pub const GOES: usize = 3;
/// The windows that are given out: where the next one begins, in rows, and its number.
static NEXT: Mutex<(usize, usize)> = Mutex::new((0, 1));
/// Rows that a crate has at least.
const LEAST: usize = 4096;
/// The part of the tables that crates may fill in a first build; the rest is for what is read again.
const FIRST_BUILD: usize = shared::ITEMS / 4 * 3;

/// About how much text each call reads.
fn sizes(all: &[Call]) -> Vec<usize> {
    let size = |c: &Call| {
        if c.kind == Kind::Run {
            0
        } else {
            text_of(c) + (64 << 10)
        }
    };
    all.iter().map(size).collect()
}
/// Gives a crate windows for `GOES` goes, each with so many rows. Crates come in the order of the plan, so that one is
/// behind all that it needs. Returns the number of the first.
fn take_windows(rows: usize) -> Result<u16, String> {
    let mut next = NEXT.lock().unwrap();
    let (mut row, first) = *next;
    let n = shared::rows(rows.max(LEAST));
    if first + GOES > shared::CRATES || row + GOES * n > shared::ITEMS {
        return Err(FULL.into());
    }
    for k in 0..GOES {
        shared::add_window(Window { no: (first + k) as u16, rows: (row as u32, (row + n) as u32) });
        row += n;
    }
    *next = (row, first + GOES);
    Ok(first as u16)
}
const FULL: &str = "the tables of the project are full";
/// Divides what the ground leaves of the tables among the crates.
fn divide(g: &G, sizes: &[usize]) -> Result<Vec<u16>, String> {
    let total: usize = sizes.iter().sum();
    let row = shared::rows(longest(g));
    let room = (FIRST_BUILD - row) / GOES;
    // For each 1000 bytes of text as many rows.
    let share = ((room * 9 / 10).saturating_sub(sizes.len() * 2 * LEAST) * 1000 / total.max(1)).min(1000);
    if share < 20 || sizes.len() * GOES + 1 >= shared::CRATES {
        return Err(format!("the project is too big for one process: {} crates", sizes.len()));
    }
    let free = place(g);
    let [text, toks] = shared::space();
    text.store(free.text, Relaxed);
    toks.store(free.toks.next_multiple_of(1 << shared::PIECE), Relaxed);
    *NEXT.lock().unwrap() = (row, 1);
    sizes.iter().map(|n| take_windows(LEAST + n * share / 1000)).collect()
}
/// Where the text and the tokens of the first crate may go, behind those of the library.
fn place(g: &G) -> Free {
    let last = |f: &dyn Fn(&load::Cut) -> usize| g.files.all().iter().map(|c| f(c)).max().unwrap_or(0);
    let text = last(&|c| c.e + load::PAD);
    let toks = last(&|c| (c.base + c.n) as usize + 2);
    Free { text: text.next_multiple_of(util::PAGE), toks: toks.next_multiple_of(util::PAGE) }
}

/// The path of a library without its ending: cargo names the one with only the metadata or the whole.
fn unended(p: &str) -> &str {
    p.strip_suffix(".rmeta").or(p.strip_suffix(".rlib")).unwrap_or(p)
}

/// With `DERUST_BY_CRATE=1` no crate is ever done in part.
static BY_CRATE: OnceLock<bool> = OnceLock::new();
/// The exit code that says: the tables are full, and another process has to begin from nothing.
const AGAIN: i32 = 75;

/// A project that is being compiled.
struct Project {
    /// `--time`
    time: bool,
    on: Arc<Image>,
    std: Vec<(String, u64)>,
    all: Vec<Call>,
    /// Which call makes the library at this path, without its ending.
    makers: HashMap<String, usize>,
    threads: usize,
    /// About how much text each reads.
    sizes: Vec<usize>,
    /// The first of the windows that each call has now, and the one that it was done with, or 0.
    first: Vec<AtomicU16>,
    done: Vec<AtomicU16>,
    /// Is all of it right and there, checks too?
    ended: Vec<AtomicBool>,
    /// The files that each call has read, as they were.
    files: Vec<Mutex<Vec<Stamp>>>,
    /// What this build has to do for each call.
    due: Mutex<Vec<Need>>,
    /// Fns of a library whose bodies are to be checked, and how many of them were wrong the last time.
    fns: Vec<Mutex<Vec<u32>>>,
    /// Who needs a crate; how many crates each still waits for; how much text there is to read from it to the end.
    users: Mutex<Vec<Vec<usize>>>,
    left: Mutex<Vec<usize>>,
    way: Mutex<Vec<usize>>,
    failed: Mutex<Option<(usize, Stop)>>,
    began: Mutex<std::time::Instant>,
    /// Microseconds: the start, and when the last front end, check of bodies and program were done.
    times: [AtomicUsize; 4],
    /// What the last build said that has changed something, if one since then has failed before that.
    before: Mutex<Option<i32>>,
    /// Versions of crates, by window, and closures that nobody needs any more: see `bury.rs`.
    dead: Mutex<(HashSet<u16>, HashSet<u32>)>,
}
impl Project {
    /// The libraries that call `i` names: name and call; and its crates of macros.
    fn externs(&self, i: usize) -> Result<(Vec<(String, usize)>, Vec<pm::Lib>), String> {
        let (mut libs, mut procs) = (vec![], vec![]);
        for (n, p) in &self.all[i].o.externs {
            match self.makers.get(unended(p)) {
                Some(k) => libs.push((n.clone(), *k)),
                None => procs.push(pm::open(n, p).ok_or_else(|| {
                    format!("`{}` needs `{p}`, which is no crate of the project", self.all[i].o.name)
                })?),
            }
        }
        Ok((libs, procs))
    }
    /// Compiles crate `i`: a library up to its signatures, and its bodies are checked if `checks`; or a program.
    fn compile(&self, i: usize, lib: bool) -> Result<(), Stop> {
        let c = &self.all[i];
        // Libraries come side by side, each on one thread; the program has all.
        let own = opts::Opts { threads: if lib { 1 } else { self.threads }, time: self.time, ..c.o.clone() };
        let fails = |e: String| {
            opts::error(&e, "");
            Stop::Failed
        };
        let (libs, procs) = self.externs(i).map_err(fails)?;
        // All that these see, and they themselves.
        let mut sees: Vec<u16> = vec![];
        let mut externs = vec![];
        for (n, k) in &libs {
            let no = self.done[*k].load(Acquire);
            assert!(no != 0, "a crate that is needed is not done");
            sees.extend(&SEES[no as usize].get().unwrap().list);
            externs.push((n.clone(), no as u64));
        }
        externs.extend(self.std.iter().filter(|x| !c.o.externs.iter().any(|e| e.0 == x.0)).cloned());
        let (mut assets, mut lenient) = (vec![], false);
        let began = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |t| t.as_nanos());
        for go in 0..GOES {
            let no = self.first[i].load(Relaxed) + go as u16;
            let _ = SEES[no as usize].set(Sees::new(sees.iter().copied().chain([no]).collect()));
            let r = drive::once(Job {
                o: &own,
                base: Some(self.on.clone()),
                externs: externs.clone(),
                procs: procs.clone(),
                given: None,
                assets: std::mem::take(&mut assets),
                drops: true,
                lenient,
                prev: GROUND.get().copied(),
                win: *shared::crate_window(no),
                env: Some(c.env),
                debug: Some(c.debug),
                only_lib: lib,
            });
            match r {
                Ok(()) => {
                    pm::end_of(&c.o.name, &c.o.metadata);
                    self.done[i].store(no, Release);
                    self.note_files(i, CRATE[no as usize].get().unwrap(), began);
                    return Ok(());
                }
                Err(Stop::Lenient) => {
                    if std::env::var_os("TREE_SAY").is_some() {
                        eprintln!("project: `{}` has an error in a declaration: all of it again", c.o.name);
                    }
                    lenient = true
                }
                Err(Stop::Again) => assets = load::WANTED.with_borrow_mut(std::mem::take),
                Err(e) => return Err(e),
            }
        }
        Err(fails(format!("`{}` needs more files each time it is read", c.o.name)))
    }
}
static SEES: [OnceLock<Sees>; shared::CRATES] = [const { OnceLock::new() }; shared::CRATES];
pub fn sees(no: u16) -> Sees {
    SEES[no as usize].get().unwrap().clone()
}

/// Threads come to readers of hundreds of crates one after the other: what one gives back the next one takes, without
/// asking the system each time.
fn keep_memory() {
    STAYS.store(std::env::var_os("DERUST_STAY").is_some(), Relaxed);
    crate::heap::share();
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        extern "C" {
            fn mallopt(what: i32, value: i32) -> i32;
        }
        mallopt(-1, i32::MAX); // M_TRIM_THRESHOLD
        mallopt(-3, 32 << 20); // M_MMAP_THRESHOLD, no more is allowed
    }
}

/// Reads all libraries of the file, and compiles the program `o` with them.
pub fn run(path: &str, o: &opts::Opts, world: bool) -> i32 {
    keep_memory();
    let mut all = calls(path, world);
    let start = std::time::Instant::now();
    let own = Call {
        o: o.clone(),
        debug: o.lines,
        kind: if o.lib { Kind::Lib } else { Kind::Program },
        needs: vec![],
        words: vec![],
        env: Box::leak(Box::new(Env {
            vars: std::env::vars()
                .filter(|x| x.0.starts_with("CARGO_") || x.0 == "OUT_DIR")
                .collect(),
            dir: std::env::current_dir().map_or(String::new(), |d| d.to_string_lossy().into_owned()),
        })),
    };
    if !world {
        all.push(own);
    }
    match project(all, o) {
        Ok(p) => {
            let p: &'static Project = Box::leak(Box::new(p));
            let r = p.build(start);
            if std::env::var_os("PROJECT_MEMORY").is_some() {
                memory(GROUND.get().unwrap());
            }
            if std::env::var_os("DERUST_STAY").is_some() {
                return p.serve(r);
            }
            r
        }
        Err(e) => {
            opts::error(&e, "");
            1
        }
    }
}
/// What a build has to do for a call.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Need {
    Nothing,
    /// A program: some bodies of its libraries have changed.
    Link,
    /// A library: some bodies are to be checked again.
    Bodies,
    All,
}
/// A file that was read, and how it was then: when it was changed last, and its length. 0: not known, so its text
/// has to be compared.
struct Stamp {
    path: std::path::PathBuf,
    changed: u128,
    len: u64,
    /// Where its text is.
    text: (usize, usize),
}
/// The time of the last change in nanoseconds, and the length.
fn stamp(p: &std::path::Path) -> Option<(u128, u64)> {
    let m = std::fs::metadata(p).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some((t.as_nanos(), m.len()))
}
/// A file that was changed so shortly before it was read may be changed once more with the same time.
const SHORTLY: u128 = 20_000_000;

impl Project {
    /// Does all that is due. The exit code.
    fn build(&'static self, start: std::time::Instant) -> i32 {
        self.start();
        par::pool(self.threads);
        pm::rest();
        if let Some((i, e)) = self.failed.lock().unwrap().take() {
            eprintln!("project: crate `{}` ({i}) failed: {e:?}", self.all[i].o.name);
            return 1;
        }
        if self.time {
            let ms = |i: usize| self.times[i].load(Relaxed) as f64 / 1e3;
            let n = self.due.lock().unwrap().iter().filter(|d| **d != Need::Nothing).count();
            eprintln!(
                "project: {n} crates, {} threads, {:.2} ms; began at {:.2}, front ends until {:.2}, checks until \
                    {:.2}, last crate until {:.2}",
                self.threads,
                start.elapsed().as_secs_f64() * 1e3,
                ms(0),
                ms(1),
                ms(2),
                ms(3)
            );
        }
        0
    }
    /// Notes which files crate `i` has read, once that is done.
    fn note_files(&self, i: usize, g: &G, began: u128) {
        let env = Some(self.all[i].env);
        let l = g
            .files
            .list()
            .into_iter()
            .filter(|f| !f.path.starts_with('<') || f.path.starts_with(load::TEXT))
            .map(|f| {
                let path = real(env, f.path.strip_prefix(load::TEXT).unwrap_or(f.path));
                let (changed, len) = stamp(&path).filter(|s| s.0 + SHORTLY < began).unwrap_or((0, 0));
                Stamp { path, changed, len, text: (f.s, f.e) }
            })
            .collect();
        *self.files[i].lock().unwrap() = l;
    }
    /// The files of call `i` that have another text now, with that; nothing for one that cannot be read.
    fn changed(&self, i: usize) -> Vec<(usize, Option<Vec<u8>>)> {
        let src = GROUND.get().unwrap().src.as_ptr();
        let mut out = vec![];
        for (k, f) in self.files[i].lock().unwrap().iter_mut().enumerate() {
            let now = stamp(&f.path);
            if now == Some((f.changed, f.len)) {
                continue;
            }
            let Ok(new) = std::fs::read(&f.path) else {
                out.push((k, None));
                continue;
            };
            let old = unsafe { std::slice::from_raw_parts(src.add(f.text.0), f.text.1 - f.text.0) };
            // The place in the tables is without a byte order mark.
            if new.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&new) != old {
                out.push((k, Some(new)));
                continue;
            }
            (f.changed, f.len) = now.unwrap_or((0, 0));
        }
        out
    }
    /// If the files `l` of library `i` have changed only within bodies of fns, puts these in place: see edits.rs. Not
    /// if a macro or a build script has it: what these do may be different now. `programs`: all that use it.
    fn new_bodies(&self, i: usize, l: &[(usize, Option<Vec<u8>>)], programs: &[usize]) -> bool {
        let g = self.table(i);
        if g.lenient.on {
            return false;
        }
        let mut files = self.files[i].lock().unwrap();
        // The names in them need their numbers before anybody reads.
        let plans: Option<Vec<_>> = l
            .iter()
            .map(|(k, text)| {
                let name = g
                    .files
                    .list()
                    .into_iter()
                    .map(|f| f.path)
                    .find(|p| real(Some(self.all[i].env), p) == files[*k].path)?;
                crate::edits::plan(g, name, text.as_ref()?)
            })
            .collect();
        let Some(plans) = plans else { return false };
        let mut edit = crate::edits::Edit::default();
        for ((k, _), p) in l.iter().zip(plans) {
            files[*k] = Stamp { path: std::mem::take(&mut files[*k].path), changed: 0, len: 0, text: p.text() };
            crate::edits::carry_out(g, left(g.win.no).unwrap(), p, &mut edit);
        }
        let programs: Vec<&'static G> = programs.iter().map(|p| self.table(*p)).collect();
        let names = g.syms.count();
        programs.iter().chain([&g]).for_each(|g| *g.nsym.get_mut() = names);
        crate::edits::forget(g, &edit, &mut self.dead.lock().unwrap().1);
        self.fns[i].lock().unwrap().extend(edit.fns);
        true
    }
    /// Puts fns in place that have come, gone or changed in library `i`, and says what has to be done for the crates
    /// above it. `changed`: its files with another text. `None`: this cannot be done in part. An error is told, and
    /// nothing has changed then.
    fn new_items(
        &self,
        i: usize,
        changed: &[(usize, Option<Vec<u8>>)],
        users: &std::collections::BTreeSet<usize>,
        due: &mut [Need],
    ) -> Option<Result<(), Stop>> {
        let g = self.table(i);
        if g.lenient.on {
            return None;
        }
        // By itself, in other rows, up to its signatures.
        let (no, first) = (self.done[i].load(Relaxed), self.first[i].load(Relaxed));
        let rows = shared::rows_used(no);
        let window = take_windows(rows + rows / 4 + 1024).ok()?;
        let stamps = std::mem::take(&mut *self.files[i].lock().unwrap());
        self.first[i].store(window, Relaxed);
        let read = self.compile(i, true);
        let other = self.done[i].swap(no, Relaxed);
        self.first[i].store(first, Relaxed);
        let mut new = std::mem::replace(&mut *self.files[i].lock().unwrap(), stamps);
        // Nobody else will ever see these.
        self.dead.lock().unwrap().0.extend(window..window + GOES as u16);
        if let Err(e) = read {
            return Some(Err(e));
        }
        let s = CRATE[other as usize].get().unwrap();
        let path = |k: usize| {
            let files = self.files[i].lock().unwrap();
            let l = g.files.list().into_iter().map(|f| f.path);
            l.into_iter().find(|p| real(Some(self.all[i].env), p) == files[k].path)
        };
        let l: Option<Vec<_>> = changed
            .iter()
            .map(|(k, text)| crate::items::plan(g, s, path(*k)?, text.as_ref()?))
            .collect();
        let l = l?;
        if s.lenient.on || !crate::items::fits(g, s, &l) {
            return None;
        }
        // From here on it is certain. The text to compare with the next time is that of `g`.
        {
            let mut files = self.files[i].lock().unwrap();
            for x in &mut new {
                let k = files.iter().position(|f| f.path == x.path)?;
                x.text = changed.iter().position(|c| c.0 == k).map_or(files[k].text, |n| l[n].text());
            }
            *files = new;
        }
        let mut edit = crate::edits::Edit::default();
        let changed = crate::items::carry_out(g, s, left(g.win.no).unwrap(), l, &mut edit);
        let above: Vec<(usize, &'static G)> = std::iter::once(&i)
            .chain(users)
            .filter(|k| self.all[**k].kind != Kind::Run && due[**k] != Need::All)
            .map(|k| (*k, self.table(*k)))
            .collect();
        let names = g.syms.count();
        above.iter().for_each(|x| *x.1.nsym.get_mut() = names);
        let scan = crate::items::Scan::new(&changed, &above.iter().map(|x| x.1).collect::<Vec<_>>());
        for (k, h) in above {
            let is_lib = self.all[k].kind == Kind::Lib;
            let found = match scan.look(h) {
                crate::items::Found::In(l) => l,
                crate::items::Found::All => {
                    due[k] = Need::All;
                    continue;
                }
            };
            let mut edit = if k == i {
                std::mem::take(&mut edit)
            } else {
                Default::default()
            };
            let mut fns: std::collections::BTreeSet<u32> = edit.fns.iter().chain(&found).copied().collect();
            // Those that are gone have code too, and nobody checks them.
            edit.fns = fns
                .iter()
                .chain(if k == i { &changed.gone[..] } else { &[] })
                .copied()
                .collect();
            if k == i {
                fns.extend(changed.new.iter().map(|x| x.0));
            }
            crate::edits::forget(h, &edit, &mut self.dead.lock().unwrap().1);
            if !is_lib {
                due[k] = due[k].max(if fns.is_empty() { Need::Link } else { Need::All });
            } else if !fns.is_empty() {
                due[k] = due[k].max(Need::Bodies);
                self.fns[k].lock().unwrap().extend(fns);
            }
        }
        // One that was wrong until now is checked no more.
        self.fns[i].lock().unwrap().retain(|f| !changed.gone.contains(f));
        crate::items::bury(g, &changed);
        due[i] = due[i].max(Need::Bodies);
        Some(Ok(()))
    }
    /// The calls that need each call, also through others.
    fn all_users(&self) -> Vec<std::collections::BTreeSet<usize>> {
        let n = self.all.len();
        let mut l = vec![std::collections::BTreeSet::new(); n];
        for i in (0..n).rev() {
            let c = &self.all[i];
            let libs = c.o.externs.iter().filter_map(|e| self.makers.get(unended(&e.1))).copied();
            let mine = l[i].clone();
            for k in libs.chain(c.needs.iter().copied()) {
                l[k].insert(i);
                l[k].extend(&mine);
            }
        }
        l
    }
    /// Builds again whatever has changed since the last time: these crates and all that need them. What `last` said,
    /// if nothing has.
    fn again(&'static self, last: i32) -> i32 {
        // An error in a library that was read by itself is not in what is there.
        let said = self.before.lock().unwrap().take().unwrap_or(last);
        let start = std::time::Instant::now();
        let n = self.all.len();
        let users = self.all_users();
        // What did not come to its end has to be done in any case.
        let mut due = self.due.lock().unwrap().clone();
        for (d, ended) in due.iter_mut().zip(&self.ended) {
            if ended.load(Relaxed) {
                *d = Need::Nothing;
            }
        }
        for i in 0..n {
            if self.all[i].kind == Kind::Run {
                continue;
            }
            // One that was never read has no files, and is due.
            let l = self.changed(i);
            if l.is_empty() || due[i] == Need::All {
                if !l.is_empty() {
                    due[i] = Need::All;
                }
            } else {
                let last = |p: &usize| self.all[*p].kind == Kind::Program && users[*p].is_empty();
                let programs: Vec<usize> =
                    users[i].iter().copied().filter(|p| self.all[*p].kind != Kind::Lib).collect();
                if std::env::var_os("PROJECT_LOG").is_some() {
                    let l: Vec<_> = programs.iter().filter(|p| !last(p)).map(|p| &self.all[*p].o.name).collect();
                    eprintln!(
                        "log {}: {} files; programs {}, not last {l:?}",
                        self.all[i].o.name,
                        l.len(),
                        programs.len()
                    );
                }
                let can = self.all[i].kind == Kind::Lib
                    && !*BY_CRATE.get_or_init(|| std::env::var_os("DERUST_BY_CRATE").is_some())
                    && programs.iter().all(|p| last(p) && self.done[*p].load(Relaxed) != 0);
                let above = &users[i];
                if can && self.new_bodies(i, &l, &programs) {
                    due[i] = Need::Bodies;
                } else {
                    let there = above
                        .iter()
                        .all(|k| self.all[*k].kind == Kind::Run || self.done[*k].load(Relaxed) != 0);
                    match (can && there).then(|| self.new_items(i, &l, above, &mut due)).flatten() {
                        Some(Ok(())) => {}
                        Some(Err(e)) => {
                            // What was due before is still.
                            for k in (0..n).filter(|k| due[*k] != Need::Nothing) {
                                self.ended[k].store(false, Relaxed);
                            }
                            *self.due.lock().unwrap() = due;
                            *self.before.lock().unwrap() = Some(said);
                            eprintln!("project: crate `{}` ({i}) failed: {e:?}", self.all[i].o.name);
                            return 1;
                        }
                        None => due[i] = Need::All,
                    }
                }
            }
            for k in &users[i] {
                due[*k] = match due[i] {
                    Need::All => Need::All,
                    Need::Bodies if self.all[*k].kind == Kind::Program => due[*k].max(Need::Link),
                    _ => due[*k],
                };
            }
        }
        if due.iter().all(|d| *d == Need::Nothing) {
            return said;
        }
        for i in (0..n).filter(|i| due[*i] != Need::Nothing) {
            self.ended[i].store(false, Relaxed);
            if due[i] != Need::All {
                continue;
            }
            self.fns[i].lock().unwrap().clear();
            // All that need it are done again too.
            let old = self.done[i].load(Relaxed);
            if old != 0 {
                self.dead.lock().unwrap().0.insert(old);
            }
            // What it had, if it ever was read, and room for more.
            let rows = match shared::rows_used(self.done[i].load(Relaxed)) {
                0 => {
                    let w = shared::crate_window(self.first[i].load(Relaxed));
                    (w.rows.1 - w.rows.0) as usize
                }
                n => n + n / 4 + 1024,
            };
            match take_windows(rows) {
                Ok(no) => self.first[i].store(no, Relaxed),
                Err(e) => {
                    opts::error(&e, "");
                    return AGAIN;
                }
            }
        }
        *self.due.lock().unwrap() = due;
        self.build(start)
    }
    /// When all is said, and nobody waits: gives back what nobody needs any more.
    fn tidy(&self) {
        let start = std::time::Instant::now();
        let is_there = |i: &usize| self.done[*i].load(Relaxed) != 0 && self.ended[*i].load(Relaxed);
        let Some(i) = (0..self.all.len()).find(|i| self.all[*i].kind == Kind::Lib && is_there(i)) else {
            return;
        };
        let (dead, closures) = std::mem::take(&mut *self.dead.lock().unwrap());
        let g = self.table(i);
        let versions = dead.len();
        crate::bury::bury(g, dead, closures);
        drive::sweep(g, &self.all[i].o);
        crate::bury::close_up(g);
        if std::env::var_os("PROJECT_LOG").is_some() {
            let [ir, needed, empty] = crate::ir::filled(g);
            let [code, free] = shared::code_kept();
            eprintln!(
                "log tidied in {:.2?}: {} versions; IR {ir} MB, {needed} needed, {empty} empty; code {code} MB, {free} \
                    free, {} buffers; {} instances, {} types, {} closures, {} rows",
                start.elapsed(),
                versions,
                g.codes.count(),
                g.insts.len(),
                g.tys.len(),
                g.clos.len(),
                NEXT.lock().unwrap().0
            );
        }
    }
    /// Waits for lines on the standard input. `build`: see `again`; the answer is a line `built`, the exit code and
    /// milliseconds. Ends with the input.
    fn serve(&'static self, mut last: i32) -> i32 {
        pm::stay();
        println!("built {last} 0");
        for l in std::io::stdin().lines() {
            match l.as_deref() {
                Ok("build") => {
                    let start = std::time::Instant::now();
                    crate::codes::forget();
                    last = self.again(last);
                    opts::end_of_report();
                    println!("built {last} {:.2}", start.elapsed().as_secs_f64() * 1e3);
                    self.tidy();
                    if last == AGAIN {
                        pm::end();
                        return last;
                    }
                }
                Ok("memory") => memory(GROUND.get().unwrap()),
                _ => break,
            }
        }
        pm::end();
        last
    }
    /// Asks for what can be done at once; the rest follows from that. A crate is read as soon as those that it needs
    /// have been, up to their signatures. Of what is ready the one with the longest way behind it goes first. Bodies
    /// come when there is nothing to read.
    fn start(&'static self) {
        let n = self.all.len();
        let mut left = vec![0; n];
        *self.began.lock().unwrap() = std::time::Instant::now();
        let due = self.due.lock().unwrap().clone();
        *self.users.lock().unwrap() = vec![vec![]; n];
        for (i, c) in self.all.iter().enumerate().filter(|x| due[x.0] != Need::Nothing) {
            let libs = c.o.externs.iter().filter_map(|e| self.makers.get(unended(&e.1))).copied();
            let mut l: std::collections::BTreeSet<usize> = libs
                .chain(c.needs.iter().copied())
                .filter(|k| due[*k] != Need::Nothing)
                .collect();
            // No program is made while a body in it may be wrong.
            if c.kind == Kind::Program {
                l.extend((0..i).filter(|k| due[*k] == Need::Bodies));
            }
            left[i] = l.len();
            let mut users = self.users.lock().unwrap();
            l.into_iter().for_each(|k| users[k].push(i));
        }
        let users = self.users.lock().unwrap().clone();
        let mut way = vec![0; n];
        for i in (0..n).rev() {
            way[i] = self.sizes[i] + users[i].iter().map(|k| way[*k]).max().unwrap_or(0);
        }
        let ready: Vec<usize> = (0..n).filter(|i| due[*i] != Need::Nothing && left[*i] == 0).collect();
        *self.way.lock().unwrap() = way;
        *self.left.lock().unwrap() = left;
        self.note(0);
        for i in ready {
            self.ask(i);
        }
    }
    fn ask(&'static self, i: usize) {
        par::task((par::FIRST, self.way.lock().unwrap()[i]), move || self.front(i));
    }
    /// Reads crate `i`, or compiles it if it is a program.
    fn front(&'static self, i: usize) {
        let kind = self.all[i].kind;
        let began = self.now();
        let need = self.due.lock().unwrap()[i];
        let (what, r) = match kind {
            _ if need == Need::Bodies => ("bodies", self.check_some(i)),
            _ if need == Need::Link => ("link", self.link_again(i)),
            Kind::Lib => ("front", self.compile(i, true)),
            Kind::Program => ("program", self.compile(i, false)),
            Kind::Run => ("run", self.execute(i)),
        };
        self.say(what, i, began);
        if let Err(e) = r {
            return self.fail(i, e);
        }
        self.ended[i].store(kind != Kind::Lib || need == Need::Bodies, Relaxed);
        if kind == Kind::Lib && need == Need::All {
            self.note(1);
            par::task((par::LATER, self.sizes[i]), move || self.check(i));
        } else {
            self.note(3);
        }
        let mut ready = vec![];
        {
            let users = self.users.lock().unwrap();
            let mut left = self.left.lock().unwrap();
            for k in &users[i] {
                left[*k] -= 1;
                if left[*k] == 0 {
                    ready.push(*k);
                }
            }
        }
        for k in ready {
            self.ask(k);
        }
    }
    /// Runs the program of call `i`. What it prints goes where cargo puts it.
    fn execute(&self, i: usize) -> Result<(), Stop> {
        let c = &self.all[i];
        let mut p = std::process::Command::new(&c.words[0]);
        p.args(&c.words[1..]).envs(&c.env.vars).current_dir(&c.env.dir);
        if let Some(dir) = c.env.vars.get("OUT_DIR") {
            let _ = std::fs::create_dir_all(dir);
            if let Ok(f) = std::fs::File::create(format!("{dir}/../output")) {
                p.stdout(f);
            }
        }
        let fails = |e: String| {
            opts::error(&format!("cannot run `{}`: {e}", c.words[0]), "");
            Stop::Failed
        };
        p.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::piped());
        let r = util::start(&mut p)
            .and_then(|c| c.wait_with_output())
            .map_err(|e| fails(e.to_string()))?;
        if !r.status.success() {
            return Err(fails(format!("{}\n{}", r.status, String::from_utf8_lossy(&r.stderr))));
        }
        Ok(())
    }
    fn table(&self, i: usize) -> &'static G {
        CRATE[self.done[i].load(Acquire) as usize].get().unwrap()
    }
    /// Checks those bodies of library `i` that have changed.
    fn check_some(&self, i: usize) -> Result<(), Stop> {
        let l = self.fns[i].lock().unwrap().clone();
        crate::compile::check_some(self.table(i), &l)?;
        // Else they are checked again the next time, whatever has changed then.
        self.fns[i].lock().unwrap().clear();
        Ok(())
    }
    fn link_again(&self, i: usize) -> Result<(), Stop> {
        drive::link_again(self.table(i), &self.all[i].o, self.threads)
    }
    /// Checks the bodies of crate `i`.
    fn check(&'static self, i: usize) {
        let g = CRATE[self.done[i].load(Acquire) as usize].get().unwrap();
        let began = self.now();
        match drive::check(g, &self.all[i].o, self.threads) {
            Ok(()) => self.ended[i].store(true, Relaxed),
            Err(e) => self.fail(i, e),
        }
        self.say("check", i, began);
        show(false);
        self.note(2);
    }
    fn now(&self) -> f64 {
        self.began.lock().unwrap().elapsed().as_secs_f64() * 1e3
    }
    /// With `PROJECT_LOG=1`: what was done from when to when.
    fn say(&self, what: &str, i: usize, began: f64) {
        static ON: OnceLock<bool> = OnceLock::new();
        if *ON.get_or_init(|| std::env::var_os("PROJECT_LOG").is_some()) {
            let c = &self.all[i];
            let name = if c.kind == Kind::Run { &c.words[0] } else { &c.o.name };
            eprintln!("log {began:9.2} {:9.2} {what:8} {name}", self.now());
        }
    }
    fn note(&self, what: usize) {
        self.times[what].store(self.began.lock().unwrap().elapsed().as_micros() as usize, Relaxed);
    }
    /// Of several errors the first one of the plan is told.
    fn fail(&self, i: usize, e: Stop) {
        let mut f = self.failed.lock().unwrap();
        if f.is_none_or(|f| f.0 > i) {
            *f = Some((i, e));
        }
        // The check that finds the error must not be among what is given up.
        if e != Stop::Elsewhere {
            par::stop();
        }
    }
}

/// Reads the library and divides the tables.
fn project(mut all: Vec<Call>, o: &opts::Opts) -> Result<Project, String> {
    // What parts of the library anybody names is below all crates.
    let mut more: Vec<(String, String)> = vec![];
    let mut base = o.base.clone();
    let home = base
        .as_ref()
        .and_then(|b| std::path::Path::new(b).parent().map(|p| p.to_path_buf()));
    if all.iter().any(|c| c.o.procmac || c.o.name == "proc_macro2") {
        if let (Ok(p), Some(Ok(b))) = (crate::realstd::more("proc_macro"), crate::realstd::base_with("proc_macro")) {
            more.push(("proc_macro".into(), p));
            base = Some(b);
        }
    }
    for c in &mut all {
        c.o.externs.retain(|e| {
            let of_std = home.is_some() && std::path::Path::new(&e.1).parent() == home.as_deref();
            if of_std && !more.contains(e) {
                more.push(e.clone());
            }
            !of_std
        });
    }
    // Code is made once for all programs, with what any of them wants to know of it.
    let of_code = |c: &&Call| c.kind != Kind::Run;
    let (lines, symbols) = (all.iter().any(|c| c.o.lines), all.iter().filter(of_code).any(|c| c.o.symbols));
    for c in &mut all {
        (c.o.lines, c.o.symbols) = (lines, symbols);
    }
    let blank = opts::Opts { externs: more, base, symbols, ..o.clone() };
    let (on, std, _) = drive::stand(&blank)?;
    let on = on.ok_or("a project needs the library")?;
    ON.store(true, Relaxed);
    let ground = opts::Opts {
        input: "<ground>".into(),
        name: "<ground>".into(),
        lib: true,
        bin: String::new(),
        rlib: String::new(),
        rmeta: String::new(),
        dep: String::new(),
        lines,
        symbols,
        ..o.clone()
    };
    drive::once(Job {
        o: &ground,
        base: Some(on.clone()),
        externs: vec![],
        procs: vec![],
        given: Some(HashMap::from([("<ground>".to_string(), &b""[..])])),
        assets: vec![],
        drops: false,
        lenient: false,
        prev: None,
        win: Window::default(),
        env: None,
        debug: None,
        only_lib: true,
    })
    .map_err(|_| "cannot read the library")?;
    let sizes = sizes(&all);
    let first = divide(GROUND.get().unwrap(), &sizes)?.into_iter().map(AtomicU16::new).collect();
    let mut makers = HashMap::new();
    for (i, c) in all.iter().enumerate() {
        for f in [&c.o.rlib, &c.o.rmeta] {
            if let Some(k) = f.strip_suffix(".rmeta").or(f.strip_suffix(".rlib")) {
                makers.insert(k.to_string(), i);
            }
        }
    }
    let done = all.iter().map(|_| AtomicU16::new(0)).collect();
    Ok(Project {
        time: o.time,
        threads: if o.threads == 0 { par::cores() } else { o.threads },
        users: Mutex::new(vec![vec![]; all.len()]),
        left: Default::default(),
        way: Default::default(),
        failed: Default::default(),
        files: all.iter().map(|_| Default::default()).collect(),
        ended: all.iter().map(|_| Default::default()).collect(),
        due: Mutex::new(vec![Need::All; all.len()]),
        before: Mutex::new(None),
        dead: Default::default(),
        fns: all.iter().map(|_| Default::default()).collect(),
        first,
        began: Mutex::new(std::time::Instant::now()),
        times: Default::default(),
        on,
        std,
        all,
        makers,
        sizes,
        done,
    })
}

/// The lists that all crates of a project enter things in, for the ground.
pub fn lists() -> One<Lists> {
    One::new(Lists { impls: Names::fixed(1 << 19), lock: Default::default() })
}
/// With `PROJECT_MEMORY=1`: how much memory each table has, and what else is large.
#[cfg(target_os = "linux")]
fn memory(g: &G) {
    use load::X0;
    let text = std::fs::read_to_string("/proc/self/smaps").unwrap_or_default();
    let (mut l, mut at): (Vec<(usize, usize, usize)>, _) = (vec![], (0, 0));
    for x in text.lines() {
        if let Some((a, b)) = x.split(' ').next().and_then(|r| r.split_once('-')) {
            if let (Ok(a), Ok(b)) = (usize::from_str_radix(a, 16), usize::from_str_radix(b, 16)) {
                at = (a, b);
            }
        } else if let Some(n) = x.strip_prefix("Rss:") {
            l.push((at.0, at.1, n.trim().trim_end_matches(" kB").trim().parse().unwrap_or(0)));
        }
    }
    let page = |a: usize, n: usize| -> usize {
        // Pages of a part of a mapping: asked one by one.
        extern "C" {
            fn mincore(a: *mut u8, n: usize, v: *mut u8) -> i32;
        }
        let (s, e) = (a & !4095, (a + n).next_multiple_of(4096));
        let mut v = vec![0u8; (e - s) / 4096];
        unsafe { mincore(s as *mut u8, e - s, v.as_mut_ptr()) };
        v.iter().filter(|x| **x & 1 != 0).count() * 4
    };
    let all: usize = l.iter().map(|x| x.2).sum();
    let mut out: Vec<(usize, String)> = vec![];
    macro_rules! tables { ($($f:ident)*) => { $(out.push((page(g.$f.raw() as usize,
        g.$f.cap() * std::mem::size_of_val(unsafe { &*g.$f.raw() })),
        stringify!($f).into()));)* } }
    tables! { modules globs adts variants fields fns consts aliases traits atys titems timpls iitems bounds cands lib_impls tys
    tylist gp lay appoff offs lxi lxs clos tsym patsym insts pbatch kinsts objs gbodies kbodies type_at made calls objcode }
    out.push((page(g.arena.raw() as usize, g.arena.len() * 8), "arena (bodies)".into()));
    let toks = g.toks as usize;
    let end = g.mac.xnext.0.load(Relaxed);
    out.push((page(toks, X0 as usize * 4), "tokens of files".into()));
    out.push((page(toks + X0 as usize * 4, (end - X0 as usize) * 4), "expansions".into()));
    out.push((page(unsafe { g.side.add(X0 as usize) } as usize, (end - X0 as usize) * 4), "sides".into()));
    if !g.sources.is_null() {
        out.push((page(*g.sources as usize, (end - X0 as usize) * 4), "sources".into()));
    }
    if !g.syms.places.1.is_null() {
        out.push((page(g.syms.places.1 as usize, X0 as usize * 4), "places".into()));
    }
    out.push((page(g.src.as_ptr() as usize, load::MADE), "text".into()));
    out.push((page(g.syms.blocks as usize, load::MADE / 16), "blocks".into()));
    out.sort();
    let known: usize = out.iter().map(|x| x.0).sum();
    eprintln!("memory: {} MB, of these known {} MB; {} mappings", all >> 10, known >> 10, l.len());
    // The rest, by the size of the mappings: many small ones, or few large ones?
    let mut by: std::collections::BTreeMap<usize, (usize, usize)> = Default::default();
    for x in &l {
        let e = by.entry(((x.1 - x.0) >> 10).next_power_of_two()).or_default();
        *e = (e.0 + 1, e.1 + x.2);
    }
    for (n, (count, kb)) in by {
        if kb > 10 << 10 {
            eprintln!("  {count:5} mappings of up to {n} KB have {} MB", kb >> 10);
        }
    }
    for (n, what) in out.iter().rev().take(16) {
        eprintln!("  {:7} MB {what}", n >> 10);
    }
}
#[cfg(not(target_os = "linux"))]
fn memory(_: &G) {}
