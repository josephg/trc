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
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex, OnceLock};

/// Is this process one for a project?
static ON: AtomicBool = AtomicBool::new(false);
#[inline]
pub fn on() -> bool {
    ON.load(Relaxed)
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

impl G {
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
    flags: [bool; 8],
}
static LEFT: [OnceLock<Left>; shared::CRATES] = [const { OnceLock::new() }; shared::CRATES];
pub fn left(no: u16) -> Option<&'static Left> {
    LEFT[no as usize].get()
}
/// All that the compiler knows of a crate that is read.
static CRATE: [OnceLock<&'static G>; shared::CRATES] = [const { OnceLock::new() }; shared::CRATES];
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
    macro_rules! one { ($($f:ident)*) => { $(new.$f = old.$f;)* } }
    one! { tymap shapemap instmap reading wbodies wclos kmap klock cbodies cnums objlock strs vtabs fnobjs lists codes cells unsure paths recs
    asm_statics }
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
        by_trait: shared::by_trait(g, g.base.timpls as usize, g.timpls.len()),
        flags: flags(g),
    };
    shared::publish_names(no, g.names.memory());
    let _ = CRATE[no as usize].set(g);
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
/// Divides what the ground leaves of the tables among the crates, each with room for `GOES` goes. The windows of call
/// `i` are number 1 + i * GOES and those behind it.
fn divide(g: &G, all: &[Call]) -> Result<(Vec<Window>, Vec<usize>), String> {
    let sizes: Vec<usize> = all
        .iter()
        .map(|c| {
            if c.kind == Kind::Run {
                0
            } else {
                text_of(c) + (64 << 10)
            }
        })
        .collect();
    let total: usize = sizes.iter().sum();
    const LEAST: usize = 8192;
    let mut row = shared::rows(longest(g));
    let room = (shared::ITEMS - row) / GOES;
    // For each 1000 bytes of text as many rows.
    let share = ((room * 9 / 10).saturating_sub(all.len() * LEAST) * 1000 / total.max(1)).min(4000);
    if share < 20 || all.len() * GOES + 1 >= shared::CRATES {
        return Err(format!("the project is too big for one process: {} crates", all.len()));
    }
    let free = place(g);
    let [text, toks] = shared::space();
    text.store(free.text, Relaxed);
    toks.store(free.toks.next_multiple_of(1 << shared::PIECE), Relaxed);
    let mut l = vec![Window::default()];
    for n in &sizes {
        for _ in 0..GOES {
            let end = row + shared::rows(LEAST + n * share / 1000);
            let no = l.len() as u16;
            l.push(Window { no, rows: (row as u32, end as u32) });
            row = end;
        }
    }
    Ok((l, sizes))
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
    /// The window that a call was done with.
    done: Vec<OnceLock<u16>>,
    /// Who needs a crate; how many crates each still waits for; how much text there is to read from it to the end.
    users: Mutex<Vec<Vec<usize>>>,
    left: Mutex<Vec<usize>>,
    way: OnceLock<Vec<usize>>,
    failed: Mutex<Option<(usize, Stop)>>,
    began: std::time::Instant,
    /// Microseconds: the start, and when the last front end, check of bodies and program were done.
    times: [AtomicUsize; 4],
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
            let no = *self.done[*k].get().expect("a crate that is needed is not done");
            sees.extend(&SEES[no as usize].get().unwrap().list);
            externs.push((n.clone(), no as u64));
        }
        externs.extend(self.std.iter().filter(|x| !c.o.externs.iter().any(|e| e.0 == x.0)).cloned());
        let (mut assets, mut lenient) = (vec![], false);
        for go in 0..GOES {
            let no = (1 + i * GOES + go) as u16;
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
                    let _ = self.done[i].set(no);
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

/// Reads all libraries of the file, and compiles the program `o` with them.
pub fn run(path: &str, o: &opts::Opts, world: bool) -> i32 {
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
            let n = p.all.len();
            let threads = p.threads;
            let p: &'static Project = Box::leak(Box::new(p));
            p.start();
            par::pool(threads);
            pm::end();
            if std::env::var_os("PROJECT_MEMORY").is_some() {
                memory(GROUND.get().unwrap());
            }
            let failed = p.failed.lock().unwrap().take();
            if let Some((i, e)) = failed {
                eprintln!("project: crate `{}` ({i}) failed: {e:?}", p.all[i].o.name);
                return 1;
            }
            if o.time {
                let ms = |i: usize| p.times[i].load(Relaxed) as f64 / 1e3;
                eprintln!(
                    "project: {n} crates, {threads} threads, {:.2} ms; began at {:.2}, front ends until {:.2}, checks \
                        until {:.2}, last crate until {:.2}",
                    start.elapsed().as_secs_f64() * 1e3,
                    ms(0),
                    ms(1),
                    ms(2),
                    ms(3)
                );
            }
            0
        }
        Err(e) => {
            opts::error(&e, "");
            1
        }
    }
}
impl Project {
    /// Asks for what can be done at once; the rest follows from that. A crate is read as soon as those that it needs
    /// have been, up to their signatures. Of what is ready the one with the longest way behind it goes first. Bodies
    /// come when there is nothing to read.
    fn start(&'static self) {
        self.note(0);
        let n = self.all.len();
        let mut left = vec![0; n];
        for (i, c) in self.all.iter().enumerate() {
            let libs = c.o.externs.iter().filter_map(|e| self.makers.get(unended(&e.1))).copied();
            let l: std::collections::BTreeSet<usize> = libs.chain(c.needs.iter().copied()).collect();
            left[i] = l.len();
            let mut users = self.users.lock().unwrap();
            l.into_iter().for_each(|k| users[k].push(i));
        }
        let users = self.users.lock().unwrap().clone();
        let mut way = vec![0; n];
        for i in (0..n).rev() {
            way[i] = self.sizes[i] + users[i].iter().map(|k| way[*k]).max().unwrap_or(0);
        }
        let ready: Vec<usize> = (0..n).filter(|i| left[*i] == 0).collect();
        let _ = self.way.set(way);
        *self.left.lock().unwrap() = left;
        for i in ready {
            self.ask(i);
        }
    }
    fn ask(&'static self, i: usize) {
        par::task((par::FIRST, self.way.get().unwrap()[i]), move || self.front(i));
    }
    /// Reads crate `i`, or compiles it if it is a program.
    fn front(&'static self, i: usize) {
        let kind = self.all[i].kind;
        let began = self.now();
        let (what, r) = match kind {
            Kind::Lib => ("front", self.compile(i, true)),
            Kind::Program => ("program", self.compile(i, false)),
            Kind::Run => ("run", self.execute(i)),
        };
        self.say(what, i, began);
        if let Err(e) = r {
            return self.fail(i, e);
        }
        if kind == Kind::Lib {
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
    /// Checks the bodies of crate `i`.
    fn check(&'static self, i: usize) {
        let g = CRATE[*self.done[i].get().unwrap() as usize].get().unwrap();
        let began = self.now();
        if let Err(e) = drive::check(g, &self.all[i].o, self.threads) {
            self.fail(i, e);
        }
        self.say("check", i, began);
        show(false);
        self.note(2);
    }
    fn now(&self) -> f64 {
        self.began.elapsed().as_secs_f64() * 1e3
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
        self.times[what].store(self.began.elapsed().as_micros() as usize, Relaxed);
    }
    /// Of several errors the first one of the plan is told.
    fn fail(&self, i: usize, e: Stop) {
        let mut f = self.failed.lock().unwrap();
        if f.is_none_or(|f| f.0 > i) {
            *f = Some((i, e));
        }
        par::stop();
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
    let (windows, sizes) = divide(GROUND.get().unwrap(), &all)?;
    shared::set_windows(windows);
    let mut makers = HashMap::new();
    for (i, c) in all.iter().enumerate() {
        for f in [&c.o.rlib, &c.o.rmeta] {
            if let Some(k) = f.strip_suffix(".rmeta").or(f.strip_suffix(".rlib")) {
                makers.insert(k.to_string(), i);
            }
        }
    }
    let done = all.iter().map(|_| OnceLock::new()).collect();
    Ok(Project {
        time: o.time,
        threads: if o.threads == 0 { par::cores() } else { o.threads },
        users: Mutex::new(vec![vec![]; all.len()]),
        left: Default::default(),
        way: Default::default(),
        failed: Default::default(),
        began: std::time::Instant::now(),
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
