//! Compiles a whole project in one process: libraries, macros, build scripts and programs, from a plan of all calls.
//! docs/design/engine.md; how the crates share the tables is in shared.rs. `DERUST_TREE` names a file with one call a
//! line, its arguments parted by 0x1f, each crate after those it needs; an argument that begins with 0x1e is a variable
//! of the environment, with 0x1b for each 0x1f in its value, one with 0x1d the directory. All are libraries; the
//! program is the call itself. `DERUST_WORLD` names a file with a whole build: each line begins with `L` for a library,
//! `P` for a program, `R` for one to run (a build script) or `O` for such a one whose output is still there, and which
//! lines have to be done before it. An argument that begins with 0x1c says which build script's output counts for the
//! call too, see `script.rs` in `plan/`: that is not known when the plan is made.
use crate::util::VArr;
use crate::{
    bodies::Order,
    drive::{self, Job, Stop},
    glob::*,
    image::{self, Free, Image},
    limits,
    load::{self, Libs},
    opts, par, pm,
    shared::{self, Lists, One, Sees, Window},
    util,
    util::SetOnce,
};
use derust_plan::script::{heard, Hears, Told};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering::*};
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

impl Left {
    /// Where a scope of macros begins in the text of files, and which.
    pub fn macro_scopes(&self) -> &'static [(u32, u32)] {
        self.log.0.get().expect("set by `finish`")
    }
    /// There are more of those. While this and the next one run nothing else may.
    pub fn more_scopes(&self, l: &[(u32, u32)]) {
        let all = [self.macro_scopes(), l].concat();
        self.log.0.set(Box::leak(Box::new(&*all.leak())));
    }
    /// Another stretch of source.
    pub fn more_files(&self, c: &'static load::Cut) {
        if let Some(l) = &self.files {
            l.add(c);
        }
    }
}
impl G {
    /// Does machine code know on which line it was? For what a panic says, or with `-g`.
    pub fn lines_wanted(&self) -> bool {
        self.lines || self.loud
    }
    /// What the crates have left that this one stands on. It is not among them itself, although `sees` has it: after
    /// its signatures it has left something, too, and its bodies are checked later.
    pub fn left_below(&self) -> impl Iterator<Item = &Left> + '_ {
        self.below.iter().filter_map(|c| c.left.get())
    }
    /// What the crate has left that has the token at `q`, if it is another one of this project.
    #[inline]
    pub fn left_by(&self, q: u32) -> Option<&Left> {
        if self.win.no == 0 {
            return None;
        }
        match self.crate_of_token(q) {
            no if no == self.win.no => None,
            no => self.left_of(no),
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
            None => &self.ground_crate().mac.made,
        }
    }
    /// The space that expansions made for this crate have, from .. to.
    pub fn expansions(&self) -> Vec<(u32, u32)> {
        let end = self.mac.space.next.0.load(Relaxed) as u32;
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
    exports: Vec<(LinkedBits, u32)>,
    firsts: Vec<(ConstId, u32)>,
    ctors: Vec<(Def, FnId)>,
    oimpls: Vec<TImplId>,
    kdefs: Vec<(ConstId, ATyId)>,
    binders: Vec<(Bound, u32)>,
    pub log: (ToldRef<&'static [(u32, u32)]>, &'static [(u32, u32)]),
    pub made: Vec<(u32, u32, u32)>,
    renamed: Vec<(u32, ModId)>,
    pub files: Option<One<Libs>>,
    pub by_trait: Vec<(TraitId, TImplId)>,
    /// Names that this crate gives to macros that are programs.
    pub foreign: Vec<u32>,
    /// Can one be led to such macros from here?
    pub macros: bool,
    /// Fns and statics that are only declared, see `G::connect`.
    pub declared: [Vec<u32>; 2],
    /// Its trait aliases.
    pub aliases: Vec<TraitId>,
    /// Names of types, aliases and traits with lifetimes.
    pub long: Vec<u32>,
    flags: [bool; 8],
}
impl G {
    /// The crate with window `no`, if that is one of those below.
    #[inline]
    pub fn crate_below(&self, no: u16) -> Option<&G> {
        // It is itself in `sees`, as the last one.
        self.below.get(self.sees.place(no)?).map(|c| &**c)
    }
    /// What the crate with window `no` has left, this one or one below.
    pub fn left_of(&self, no: u16) -> Option<&Left> {
        if no == self.win.no {
            Some(self)
        } else {
            self.crate_below(no)
        }?
        .left
        .get()
    }
    /// The library, as the empty crate that stands on it. It reads the bodies of the library.
    pub fn ground_crate(&self) -> &G {
        self.ground.as_deref().unwrap_or(self)
    }
    /// The crate that has row `i` of a table of items, if that is not this one. Bodies are read and constants built as
    /// that one: what is made for them, such as the constants within, gets rows of the crate that reads, and all
    /// programs share it.
    pub fn other_owner(&self, i: impl Key) -> Option<&G> {
        if self.win.no == 0 {
            return None;
        }
        match shared::crate_of_row(i.row() as u32) {
            no if no == self.win.no => None,
            0 => Some(self.ground_crate()),
            no => Some(self.crate_below(no).expect("a crate that this one does not stand on")),
        }
    }
    /// The fns and statics that the library only declares, found once: rows of its constants are written while bodies
    /// are read, and no program has to look at them all.
    pub fn ground_declared(&self) -> &[Vec<u32>; 2] {
        self.ground_crate().all_declared.get().expect("the library comes first")
    }
}

fn flags(g: &G) -> [bool; 8] {
    [
        g.dr.peek(),
        g.hc.peek(),
        g.adtb.peek(),
        g.mayd.peek(),
        image::externs(g),
        g.packed.load(Relaxed),
        g.owned.load(Relaxed),
        g.aliased.load(Relaxed),
    ]
}
/// What decides how code is made of a body. Only programs that agree in all of it use the same machine code: with
/// `-C panic=abort`, for example, there is nothing in it for a panic that goes through.
#[derive(Clone, PartialEq)]
struct Way {
    opt: crate::opt::Opt,
    features: Vec<String>,
    unwind: bool,
    aborts: bool,
    loud: bool,
    ub: bool,
    /// The static with `#[global_allocator]`, see `G::galloc`: what allocates calls its methods, and is taken into
    /// others.
    allocator: u32,
}
impl Way {
    fn of(g: &G) -> Way {
        Way {
            opt: g.opt,
            features: g.features.clone(),
            unwind: g.unwind,
            aborts: g.aborts,
            loud: g.loud,
            ub: g.ub,
            allocator: g.galloc.load(Relaxed),
        }
    }
}
/// The code that was made in one way, by instance, and what is known on the way there. All else that refers to code,
/// such as a vtable, does it by the number of an instance, which is the same for all: each program finds its own.
pub struct Code {
    way: Way,
    codes: shared::One<shared::Codes>,
    pub made: shared::Stages,
    calls: VArr<u32>,
    batches: VArr<crate::link::Batch>,
    pub taken: shared::One<shared::Taken>,
    pub done: shared::One<[crate::inline::Done; crate::inline::SORTS]>,
}
static CODE: Mutex<Vec<&'static Code>> = Mutex::new(vec![]);
impl Code {
    /// Program `g` of a project is about to make code, and all that decides how is known: from now on its tables for
    /// code are those of its way.
    pub fn choose(g: &G) {
        let Some(ground) = g.ground.as_deref() else {
            return;
        };
        // It is put together again.
        if g.codes.is_told() {
            return;
        }
        let code = Code::of(ground, g);
        g.codes.tell(code.codes);
        g.taken.tell(code.taken);
        g.done.tell(code.done);
        g.made.tell(code.made.shared());
        let end = ENDS.get().and_then(|ends| *ends.last()?).unwrap_or(usize::MAX);
        g.calls.tell(code.calls.shared().up_to(end));
        g.pbatch.tell(code.batches.shared());
    }
    /// That of the way in which `new` makes code. The first is in the tables of `old`, the library.
    fn of(old: &G, new: &G) -> &'static Code {
        let mut all = CODE.lock().unwrap();
        if all.is_empty() {
            // No program has made code yet: these are the rows of the image, which are there without being counted.
            old.pbatch.set_len(old.pbatch.len().max(old.base.insts as usize));
            all.push(Box::leak(Box::new(Code {
                way: Way::of(old),
                codes: *old.codes,
                made: old.made.shared(),
                calls: old.calls.shared(),
                batches: old.pbatch.shared(),
                taken: *old.taken,
                done: *old.done,
            })));
        }
        let way = Way::of(new);
        if let Some(code) = all.iter().find(|c| c.way == way) {
            return code;
        }
        let code: &Code = Box::leak(Box::new(Code {
            way,
            codes: shared::One::new(Default::default()),
            made: old.made.another(),
            calls: VArr::new(old.calls.cap()),
            batches: VArr::new(old.pbatch.cap()),
            taken: shared::One::new(Default::default()),
            done: shared::One::new(Default::default()),
        }));
        // What the image has is there in each way; whether a program can use it is asked apart, see `G::unfit`.
        code.batches.extend(old.pbatch.slice(0, old.base.insts as usize));
        all.push(code);
        code
    }
    /// All that there is.
    pub fn all() -> Vec<&'static Code> {
        CODE.lock().unwrap().clone()
    }
}
/// The tables with windows, each with its number.
macro_rules! windowed {
    ($m:ident) => {
        $m! { 1 modules 2 globs 3 adts 4 variants 5 fields 6 fns 7 consts 8 aliases 9 traits 10 atys 11 titems 12 timpls
        13 iitems 14 bounds 15 cands 16 lib_impls }
    };
}
/// The tables without windows, in which all crates take row by row.
macro_rules! common {
    ($m:ident) => {
        $m! { impl_links item_links tylist offs lxs shapes clos states tsym patsym insts kinsts objs gbodies kbodies
        type_at arena objcode calls }
    };
}
/// The ground is there: nothing is added to what it has.
fn settle(g: &G) {
    macro_rules! lens { ($($n:literal $f:ident)*) => { $(shared::set_ground_len($n, g.$f.len());)* } }
    windowed! { lens }
    shared::set_ground_len(17, g.mac.defs.len());
    shared::set_ground_len(18, g.mac.list.len());
    shared::set_ground_len(19, g.mac.scopes.len());
    // Each piece of the space for expansions has one owner.
    let next = &g.mac.space.next.0;
    next.store(next.load(Relaxed).next_multiple_of(1 << shared::PIECE), Relaxed);
    let _ = g.all_declared.set(g.all_declared());
    let library = place(g);
    for (of, used) in [
        (limits::Shared::Types, g.tys.len()),
        (limits::Shared::Text, library.text),
        (limits::Shared::Tokens, library.toks),
        (limits::Shared::MadeText, g.mac.text.0.load(Relaxed)),
        (limits::Shared::Expansions, next.load(Relaxed)),
        (limits::Shared::Symbols, g.syms.count()),
        (limits::Shared::Buffers, g.old.parts.len()),
        (limits::Shared::Code, 0),
    ] {
        limits::begins_at(of, used);
    }
    macro_rules! ends { ($($f:ident)*) => { vec![$(limits::room(stringify!($f), g.$f.len()),)*] } }
    let _ = ENDS.set(common! { ends });
}
/// Where the tables of `common` end, if `DERUST_TABLES` says so.
static ENDS: OnceLock<Vec<Option<usize>>> = OnceLock::new();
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
    (new.mac.space.next, new.mac.text) = (old.mac.space.next, old.mac.text);
    let mut ends = ENDS.get().into_iter().flatten().copied();
    macro_rules! same { ($($f:ident)*) => { $(
        let end = ends.next().flatten().unwrap_or(usize::MAX);
        new.$f = old.$f.shared().up_to(end).into();
    )* } }
    common! { same }
    new.lists = old.lists;
    // Until `Code::choose`, as are `codes`, `taken` and `done`. No code is made before that.
    new.made = SetOnce::new(old.made.shared());
    new.pbatch = SetOnce::new(old.pbatch.shared());
    // Lists by kinds of types are not kept yet when crates come side by side: long lists are read from end to end.
    new.crowds.limits = (u32::MAX, u32::MAX);
}

/// The symbols, which the lexer needs first.
pub fn symbols(old: &G, new: &G) {
    let mine = new.syms.get_mut();
    let (strict, e15, e24) = (mine.strict, mine.e15, mine.e24);
    *mine = old.syms.for_other();
    mine.text_at(new.mac.text, new.src, strict);
    (mine.e15, mine.e24) = (e15, e24);
}

/// Puts what the library and the crates below have for others where the compiler looks for it.
pub fn enter(old: &G, new: &G, base: &Image) {
    base.load_code(new);
    new.old.get_mut().share(&old.old);
    let w = new.win.no;
    let below = || new.below.iter().map(|c| c.left.get().expect("a crate below is not done"));
    new.names.get_mut().stand_among(
        &old.names,
        Route {
            own: w,
            lists: old.lists.unwrap(),
            tys: old.tys.shared(),
            roots: below()
                .map(|l| NameSlot {
                    key: l.krate.dollar as u64 + 1,
                    ty: l.krate.root.def(),
                    tvis: ModId::TOP,
                    val: Def::NONE,
                    vvis: ModId::TOP,
                })
                .collect(),
            sees: new.sees.clone(),
            tables: new.below.iter().map(|c| c.names.own()).collect(),
        },
    );
    new.core.set(old.core.peek());
    new.prel.put(old.prel.peek());
    for (to, from) in new.lang.iter().zip(&old.lang) {
        to.set(from.peek());
    }
    let mut f = flags(old);
    f[4] = old.has_externs.peek();
    for l in below() {
        f.iter_mut().zip(l.flags).for_each(|(a, b)| *a |= b);
    }
    for (cell, flag) in [(&new.dr, f[0]), (&new.hc, f[1]), (&new.adtb, f[2]), (&new.has_externs, f[4])] {
        cell.put(flag);
    }
    new.mayd.put(new.mayd.peek() | (f[3]));
    new.packed.store(f[5], Relaxed);
    new.owned.store(f[6], Relaxed);
    new.aliased.store(f[7], Relaxed);
    new.mac.core.put(old.mac.core.peek());
    new.mac.procs.put(old.mac.procs.peek());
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
    let by_crate = new.files.by_crate.get_mut();
    by_crate.extend(new.below.iter().filter_map(|c| Some((c.win.no, c.left.get()?.files?))));
    by_crate.sort_by_key(|x| x.0);
    let crates = new.crates.get_mut();
    crates.extend(old.crates[..old.crates.len() - 1].iter().cloned());
    crates.extend(below().map(|x| x.krate.clone()));
}

/// The signatures of a library are known, and its macros: from now on others may use it.
pub fn finish(g: &G, id: u64) {
    if g.win.no == 0 {
        return settle(g);
    }
    crate::fx::opaque::ends(g);
    image::leave(g, id);
    let no = g.win.no;
    let own = |i: u32| shared::crate_of_row(i) == no;
    let of = |x: LinkedBits| match x.get() {
        Linked::Fn(f) => own(f.bits()),
        Linked::Static(c) => own(c.bits()),
    };
    let l = Left {
        krate: g.crates.last().unwrap().clone(),
        exports: g.exports.lock().unwrap().iter().filter(|x| of(x.0)).copied().collect(),
        firsts: g.firsts.lock().unwrap().iter().filter(|x| own(x.0.bits())).copied().collect(),
        ctors: g
            .ctors
            .lock()
            .unwrap()
            .iter()
            .filter(|x| own(x.1.bits()))
            .map(|(a, b)| (*a, *b))
            .collect(),
        oimpls: g.oimpls.lock().unwrap().iter().filter(|x| own(x.bits())).copied().collect(),
        kdefs: g.kdefs.lock().unwrap().iter().filter(|x| own(x.0.bits())).copied().collect(),
        binders: g.binders.lock().unwrap().iter().filter(|x| g.mine(x.1)).copied().collect(),
        log: g
            .mac
            .logs
            .last()
            .map(|l| (ToldRef::new(Some(Box::leak(Box::new(l.0)))), l.1))
            .unwrap(),
        made: g.mac.made.clone(),
        renamed: g.mac.renamed.iter().filter(|x| x.1 == g.root.peek()).copied().collect(),
        files: g.files.old.last().copied().filter(|l| g.mine(l.first())),
        macros: g.mac.procs.peek(),
        declared: g.own_declared(),
        aliases: g.own_traits().filter(|t| g.traits[*t].is_alias()).collect(),
        long: crate::life::long_names(g, true),
        foreign: g.names.new_ones().filter_map(|e| crate::order::foreign(g, &e)).collect(),
        by_trait: shared::by_trait(g, g.base.timpls.row(), g.timpls.len()),
        flags: flags(g),
    };
    if let Some(files) = l.files {
        g.files.by_crate.get_mut().push((no, files));
        g.files.by_crate.get_mut().sort_by_key(|x| x.0);
    }
    let _ = g.left.set(l);
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lib,
    Program,
    /// A program to run, for what it writes.
    Run,
    /// The same, that has run before and need not again.
    Old,
}
impl Kind {
    /// Is it no crate, but the run of a build script?
    fn is_script(self) -> bool {
        matches!(self, Kind::Run | Kind::Old)
    }
}
struct Call {
    o: opts::Opts,
    env: &'static Env,
    kind: Kind,
    /// Which calls have to be done before.
    needs: Vec<usize>,
    /// Does it want debug information?
    debug: bool,
    /// Of `Run`: the program and its arguments. Else those of the compiler.
    words: Vec<String>,
    /// What it gets from build scripts besides.
    hears: Vec<Hears>,
}
/// What a crate is compiled with, once the build scripts that it hears from have run.
struct Known {
    o: opts::Opts,
    env: &'static Env,
    /// The words and variables that came from these.
    more: (Vec<String>, Vec<(String, String)>),
}

fn calls(path: &str, world: bool) -> Result<Vec<Call>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("couldn't read the plan `{path}`: {e}"))?;
    let _ = PLAN.set(text.clone());
    let l: Vec<Call> = text.lines().map(|l| call(l.split('\x1f'), world)).collect();
    // What one call says of directories holds for all: the paths in them are unlike anyway.
    l.iter().for_each(|c| image::look_in(&c.o.dirs));
    Ok(l)
}
fn call<'a>(mut parts: impl Iterator<Item = &'a str>, world: bool) -> Call {
    let (mut kind, mut needs) = (Kind::Lib, vec![]);
    if world {
        kind = match parts.next() {
            Some("L") => Kind::Lib,
            Some("R") => Kind::Run,
            Some("O") => Kind::Old,
            _ => Kind::Program,
        };
        needs = parts.next().unwrap_or("").split(' ').filter_map(|n| n.parse().ok()).collect();
    }
    let (mut env, mut words, mut hears) = (Env::default(), vec![], vec![]);
    for a in parts {
        match a.chars().next() {
            Some('\x1c') => hears.extend(Hears::parse(&a[1..])),
            Some('\x1e') => env
                .vars
                .extend(a[1..].split_once('=').map(|x| (x.0.into(), x.1.replace('\x1b', "\x1f")))),
            Some('\x1d') => env.dir = a[1..].into(),
            _ => words.push(a.to_string()),
        }
    }
    let args = if kind.is_script() {
        vec!["x.rs".to_string()]
    } else {
        words.clone()
    };
    let o = opts::parse(args.leak());
    Call { debug: o.lines, o, env: Box::leak(Box::new(env)), kind, needs, words, hears }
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
        if c.kind.is_script() {
            0
        } else {
            text_of(c) + (64 << 10)
        }
    };
    all.iter().map(size).collect()
}
/// Gives a crate a window with so many rows, for one go. `first`: the number of its first go, if this is not that. It
/// is asked for when the go begins, so that a crate is behind all that it needs.
fn take_window(rows: usize, first: Option<u16>) -> Result<u16, Stop> {
    let mut next = NEXT.lock().unwrap();
    let (row, no) = *next;
    let n = shared::rows(rows.max(LEAST));
    if no >= limits::end(limits::Shared::Crates) || row + n > limits::end(limits::Shared::Rows) {
        limits::note_full(FULL);
        return Err(Stop::Full);
    }
    let first = first.unwrap_or(no as u16);
    shared::add_window(Window { no: no as u16, rows: (row as u32, (row + n) as u32), first });
    *next = (row + n, no + 1);
    Ok(no as u16)
}
const FULL: &str = "the project is too big for one process: its tables are full";
/// How many rows each crate gets in its first go: by its text, as many as there are, with room for those that need more
/// goes. One that then has too few gets more, see `Stop::Room`.
fn divide(g: &G, sizes: &[usize]) -> Vec<usize> {
    let total: usize = sizes.iter().sum();
    let row = shared::rows(longest(g));
    limits::begins_at(limits::Shared::Rows, row);
    limits::begins_at(limits::Shared::Crates, 1);
    let room = (FIRST_BUILD - row) / 2;
    // For each 1000 bytes of text. Of 1247 crates in six plans the median needs 0.6, and one in a hundred more than 12.
    let share = (room.saturating_sub(sizes.len() * LEAST) * 1000 / total.max(1)).min(50);
    let free = place(g);
    let [text, toks] = shared::space();
    text.store(free.text, Relaxed);
    toks.store(free.toks.next_multiple_of(1 << shared::PIECE), Relaxed);
    *NEXT.lock().unwrap() = (row, 1);
    sizes.iter().map(|n| LEAST + n * share / 1000).collect()
}
/// Where the text and the tokens of the first crate may go, behind those of the library.
fn place(g: &G) -> Free {
    let last = |f: &dyn Fn(&load::Cut) -> usize| g.files.all().iter().map(|c| f(c)).max().unwrap_or(0);
    let text = last(&|c| c.e + load::PAD);
    let toks = last(&|c| (c.base + c.n) as usize + 2);
    Free {
        text: text.next_multiple_of(crate::memory::PAGE),
        toks: toks.next_multiple_of(crate::memory::PAGE),
    }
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
    /// See `G::ground`.
    ground: Arc<G>,
    /// What the build script of each call has said, when it ran last.
    told: Vec<Mutex<Option<Arc<Told>>>>,
    /// See `Project::know`.
    known: Vec<Mutex<Option<Arc<Known>>>>,
    /// What is known of each call's crate, once it was read. Nobody else but the crates above holds it: one that is
    /// replaced goes when they are.
    crates: Vec<Mutex<Option<Arc<G>>>>,
    /// `--time`
    time: bool,
    on: Arc<Image>,
    std: Vec<(String, u64)>,
    all: Vec<Call>,
    /// Which call makes the library at this path, without its ending.
    makers: HashMap<String, usize>,
    threads: usize,
    /// `-Z body-order`, for all crates.
    order: Order,
    /// About how much text each reads.
    sizes: Vec<usize>,
    /// The place of each among all, whatever order the plan has them in: see `shared::steady`.
    ranks: Vec<u32>,
    /// How many rows each call gets when it is read the next time, and the window that it was done with, or 0.
    rows: Vec<AtomicUsize>,
    done: Vec<AtomicU16>,
    /// Is all of it right and there, checks too?
    ended: Vec<AtomicBool>,
    /// Does this process wait for edits? Then an earlier build may have filled its tables, and another process begins
    /// with empty ones. Else the project has no room in any.
    stays: AtomicBool,
    /// The files that each call has read, as they were.
    files: Vec<Mutex<Vec<Stamp>>>,
    /// What this build has to do for each call.
    due: Mutex<Vec<Need>>,
    /// Fns of a library whose bodies are to be checked, and how many of them were wrong the last time.
    fns: Vec<Mutex<Vec<FnId>>>,
    /// Who needs a crate; how many crates each still waits for; how much text there is to read from it to the end.
    users: Mutex<Vec<Vec<usize>>>,
    left: Mutex<Vec<usize>>,
    way: Mutex<Vec<usize>>,
    failed: Mutex<Option<(usize, Stop)>>,
    began: Mutex<std::time::Instant>,
    /// Microseconds: the start, and when the last front end, check of bodies and program were done.
    times: [AtomicUsize; 4],
}
impl Project {
    /// The words and variables that call `i` gets from build scripts, which have run.
    fn told_to(&self, i: usize) -> (Vec<String>, Vec<(String, String)>) {
        let hears = &self.all[i].hears;
        let told: HashMap<usize, Arc<Told>> = hears
            .iter()
            .filter_map(|h| Some((h.run(), self.told[h.run()].lock().unwrap().clone()?)))
            .collect();
        let nothing = Told::default();
        heard(hears, |run| told.get(&run).map_or(&nothing, |t| t))
    }
    /// What crate `i` is compiled with, by what build scripts have said last.
    fn know(&self, i: usize) -> Result<Arc<Known>, Stop> {
        let c = &self.all[i];
        let more = self.told_to(i);
        let mut known = self.known[i].lock().unwrap();
        if let Some(k) = known.as_ref().filter(|k| k.more == more) {
            return Ok(k.clone());
        }
        let k = if more.0.is_empty() && more.1.is_empty() {
            Known { o: c.o.clone(), env: c.env, more }
        } else {
            let words: Vec<String> = c.words.iter().chain(&more.0).cloned().collect();
            let mut o = opts::parse(&words);
            image::look_in(&o.dirs);
            // What the project has made of the options holds for these as well.
            (o.externs, o.base) = (c.o.externs.clone(), c.o.base.clone());
            (o.lines, o.symbols) = (c.o.lines, c.o.symbols);
            let mut env = Env { vars: c.env.vars.clone(), dir: c.env.dir.clone() };
            env.vars.extend(more.1.iter().cloned());
            Known { o, env: Box::leak(Box::new(env)), more }
        };
        let k = Arc::new(k);
        *known = Some(k.clone());
        Ok(k)
    }
    /// The same, for a crate that has been read.
    fn known(&self, i: usize) -> Arc<Known> {
        self.known[i].lock().unwrap().clone().expect("a crate that was read is known")
    }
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
        let c = self.know(i)?;
        // Libraries come side by side, each on one thread; the program has all.
        let mut own = opts::Opts {
            threads: if lib { 1 } else { self.threads },
            time: self.time,
            body_order: self.order,
            ..c.o.clone()
        };
        let fails = |e: String| {
            opts::error(&e, "");
            Stop::Failed
        };
        let (mut libs, procs) = self.externs(i).map_err(fails)?;
        let (mut assets, mut lenient): (Vec<String>, bool) = (vec![], false);
        let began = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |t| t.as_nanos());
        let (mut goes, mut first) = (0, None);
        while goes < GOES {
            // All that these stand on, and they themselves.
            let mut below: HashMap<u16, Arc<G>> = HashMap::new();
            let mut externs = vec![];
            for (n, k) in &libs {
                let no = self.done[*k].load(Acquire);
                assert!(no != 0, "a crate that is needed is not done");
                let g = self.table(*k);
                below.extend(g.below.iter().map(|c| (c.win.no, c.clone())));
                below.insert(no, g);
                externs.push((n.clone(), no as u64));
            }
            externs.extend(self.std.iter().filter(|x| !c.o.externs.iter().any(|e| e.0 == x.0)).cloned());
            let rows = self.rows[i].load(Relaxed);
            let no = take_window(rows, first)?;
            first = first.or(Some(no));
            shared::set_rank(no, self.ranks[i]);
            let sees = Sees::new(below.keys().copied().collect(), no);
            let below = sees.list.iter().filter_map(|no| below.remove(no)).collect();
            let r = caught(no, || {
                drive::once(Job {
                    o: &own,
                    base: Some(self.on.clone()),
                    externs,
                    procs: procs.clone(),
                    given: None,
                    assets: assets.clone(),
                    drops: true,
                    lenient,
                    prev: Some(self.ground.clone()),
                    win: *shared::crate_window(no),
                    below,
                    sees,
                    env: Some(c.env),
                    debug: Some(self.all[i].debug),
                    only_lib: lib,
                })
            });
            match r {
                Ok(g) => {
                    pm::end_of(&c.o.name, &c.o.metadata);
                    if Self::says() {
                        eprintln!("rows {} of {rows} for {} bytes: {}", shared::rows_used(no), self.sizes[i], c.o.name);
                    }
                    self.note_files(i, &g, began);
                    let old = self.crates[i].lock().unwrap().replace(g);
                    self.done[i].store(no, Release);
                    // What only it has held goes with it, for which nobody has to wait.
                    drop(old);
                    return Ok(());
                }
                // This one does not count: there is an end to it, as the rows are.
                Err(Stop::Room) => {
                    if Self::says() {
                        eprintln!("rows {rows} were too few for {}", c.o.name);
                    }
                    self.rows[i].store(rows.max(LEAST) * 4, Relaxed);
                    continue;
                }
                Err(Stop::Lenient) => {
                    if std::env::var_os("TREE_SAY").is_some() {
                        eprintln!("project: `{}` has an error in a declaration: all of it again", c.o.name);
                    }
                    lenient = true
                }
                // Those of the goes before are needed as well. While each go finds more, it is not in vain.
                Err(Stop::Again) => {
                    let known = assets.len();
                    let wanted = load::WANTED.with_borrow_mut(std::mem::take);
                    if Self::says() {
                        eprintln!("files that {} finds to be needed: {wanted:?}", c.o.name);
                    }
                    assets.extend(
                        wanted
                            .into_iter()
                            .filter(|name| !assets[..known].contains(name))
                            .collect::<Vec<_>>(),
                    );
                    if assets.len() > known {
                        continue;
                    }
                }
                // Impls of crates that it never names were in its way.
                Err(Stop::More) => {
                    let spare = drive::SPARE.take();
                    if spare.is_empty() {
                        return Err(Stop::More);
                    }
                    libs.retain(|x| !spare.contains(&x.0));
                    own.externs.retain(|x| !spare.contains(&x.0));
                }
                Err(e) => return Err(e),
            }
            goes += 1;
        }
        Err(fails(format!("`{}` needs more files each time it is read", c.o.name)))
    }
}
/// `work()`, for the crate with window `no`. An error that nobody has caught on the way, as when a table is full, is
/// told here: the thread is one of the pool, and all wait for what it does.
fn caught<R>(no: u16, work: impl FnOnce() -> Result<R, Stop>) -> Result<R, Stop> {
    guard(work).unwrap_or_else(|e| {
        if e.msg == crate::instances::ELSEWHERE {
            return Err(Stop::Elsewhere);
        }
        if shared::is_full(no, 0) {
            return Err(Stop::Room);
        }
        opts::error(&e.msg, "");
        Err(Stop::Failed)
    })
}
/// Reads all libraries of the file, and compiles the program `o` with them.
pub fn run(path: &str, o: &opts::Opts, world: bool) -> i32 {
    let parts = std::env::var(PARTS).unwrap_or_default();
    std::env::remove_var(PARTS);
    let _ = BEGAN.set((if world { "DERUST_WORLD" } else { "DERUST_TREE" }, path.to_string(), parts));
    let mut all = match calls(path, world) {
        Ok(all) => all,
        Err(e) => {
            opts::error(&e, "");
            return 1;
        }
    };
    let start = std::time::Instant::now();
    let own = Call {
        o: o.clone(),
        debug: o.lines,
        kind: if o.lib { Kind::Lib } else { Kind::Program },
        needs: vec![],
        words: vec![],
        hears: vec![],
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
                memory(&p.ground);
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
        crate::internal::forget();
        self.start();
        par::pool(self.threads);
        pm::rest();
        let failed = self.failed.lock().unwrap().take();
        // Whatever else was found: it may come from that.
        if limits::full().is_some() {
            return self.is_full();
        }
        // Bodies make constants, for which each crate has so much room: with more it goes from its beginning.
        if failed.is_some() {
            let done = |i: &usize| self.done[*i].load(Relaxed);
            let l: Vec<usize> = (0..self.all.len())
                .filter(|i| done(i) != 0 && shared::is_full(done(i), 0))
                .collect();
            if !l.is_empty() {
                self.reread(&l);
                return self.again(1);
            }
        }
        static BUILT: AtomicBool = AtomicBool::new(false);
        let is_first = !BUILT.swap(true, Relaxed);
        if matches!(failed, Some((_, Stop::More))) {
            if let Some(code) = with_more_of_std(is_first) {
                return code;
            }
        }
        if let Some((i, e)) = failed {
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
    /// The tables are full: says so, and gives the exit code.
    #[cold]
    fn is_full(&self) -> i32 {
        limits::tell();
        if self.stays.load(Relaxed) {
            AGAIN
        } else {
            1
        }
    }
    /// All of the crates `l`, and of those that need them, is due.
    #[cold]
    fn reread(&self, l: &[usize]) {
        let users = self.all_users();
        let mut due = self.due.lock().unwrap();
        for i in l {
            if Self::says() {
                eprintln!("log rows were too few for the bodies of {}", self.all[*i].o.name);
            }
            for i in users[*i].iter().chain([i]) {
                due[*i] = Need::All;
                self.ended[*i].store(false, Relaxed);
            }
        }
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
    /// Adds the files that bodies of crate `i` have asked for since `note_files`: whoever needs one reads it then. How
    /// they were at that time is not known, so their text is compared.
    fn note_late_files(&self, i: usize) {
        if self.done[i].load(Acquire) == 0 {
            return;
        }
        let mut known = self.files[i].lock().unwrap();
        for f in self.table(i).files.list() {
            if f.path.starts_with('<') && !f.path.starts_with(load::TEXT) {
                continue;
            }
            // By its path: of one that was edited the older texts are in the list, too.
            let path = real(Some(self.all[i].env), f.path.strip_prefix(load::TEXT).unwrap_or(f.path));
            if !known.iter().any(|k| k.path == path) {
                known.push(Stamp { path, changed: 0, len: 0, text: (f.s, f.e) });
            }
        }
    }
    /// Is there a file now that crate `i` has looked for in vain?
    fn has_new_file(&self, i: usize) -> bool {
        self.done[i].load(Acquire) != 0
            && self
                .table(i)
                .files
                .absent
                .lock()
                .unwrap()
                .iter()
                .any(|path| real(Some(self.all[i].env), path).exists())
    }
    /// Is what call `i` makes gone, a program or a library of macros?
    fn is_gone(&self, i: usize) -> bool {
        let c = &self.all[i];
        c.kind == Kind::Program && !c.o.bin.is_empty() && !real(Some(c.env), &c.o.bin).exists()
    }
    /// The files of call `i` that have another text now, with that; nothing for one that cannot be read.
    fn changed(&self, i: usize) -> Vec<(usize, Option<Vec<u8>>)> {
        self.note_late_files(i);
        let src = self.ground.src;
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
            let old = &src[f.text.0..f.text.1];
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
    fn new_bodies(&self, i: usize, l: Vec<(usize, Option<Vec<u8>>)>, programs: &[usize]) -> bool {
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
                crate::edits::plan(&g, name, text.as_ref()?)
            })
            .collect();
        let Some(plans) = plans else { return false };
        let mut edit = crate::edits::Edit::default();
        for ((k, _), p) in l.iter().zip(plans) {
            files[*k] = Stamp { path: std::mem::take(&mut files[*k].path), changed: 0, len: 0, text: p.text() };
            crate::edits::carry_out(&g, g.left.get().unwrap(), p, &mut edit);
        }
        let programs: Vec<Arc<G>> = programs.iter().map(|p| self.table(*p)).collect();
        let names = g.syms.count();
        programs.iter().chain([&g]).for_each(|g| g.nsym.put(names));
        crate::edits::forget(&g, &edit);
        self.fns[i].lock().unwrap().extend(edit.fns);
        true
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
        let start = std::time::Instant::now();
        let n = self.all.len();
        let users = self.all_users();
        let mut due = vec![Need::Nothing; n];
        for i in 0..n {
            let ended = self.ended[i].load(Relaxed);
            // What did not come to its end has to be done in any case.
            let was = self.due.lock().unwrap()[i];
            due[i] = due[i].max(if ended { Need::Nothing } else { was });
            if self.all[i].kind.is_script() {
                continue;
            }
            // One that was never read has no files, and is due.
            let l = self.changed(i);
            let is_other = self.has_new_file(i);
            if is_other || l.is_empty() || due[i] == Need::All {
                if is_other || !l.is_empty() {
                    due[i] = Need::All;
                } else if self.is_gone(i) {
                    due[i] = due[i].max(Need::Link);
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
                due[i] = if can && self.new_bodies(i, l, &programs) {
                    Need::Bodies
                } else {
                    Need::All
                };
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
            return last;
        }
        let mut wanted = 0;
        for i in (0..n).filter(|i| due[*i] != Need::Nothing) {
            self.ended[i].store(false, Relaxed);
            if due[i] != Need::All {
                continue;
            }
            self.fns[i].lock().unwrap().clear();
            // What it had, if it ever was read, and room for more.
            let rows = match shared::rows_used(self.done[i].load(Relaxed)) {
                0 => self.rows[i].load(Relaxed),
                n => n + n / 2 + 1024,
            };
            self.rows[i].store(rows, Relaxed);
            wanted += shared::rows(rows.max(LEAST));
        }
        let (row, no) = *NEXT.lock().unwrap();
        let many = due.iter().filter(|d| **d == Need::All).count();
        // With room for another go of some.
        if row + wanted + wanted / 4 > limits::end(limits::Shared::Rows)
            || no + many + many / 4 > limits::end(limits::Shared::Crates)
        {
            limits::note_full(FULL);
        }
        if limits::full().is_some() {
            return self.is_full();
        }
        crate::edits::forget_failed(&self.ground);
        *self.due.lock().unwrap() = due;
        self.build(start)
    }
    /// Waits for lines on the standard input. `build`: see `again`; the answer is a line `built`, the exit code and
    /// milliseconds. Ends with the input.
    fn serve(&'static self, mut last: i32) -> i32 {
        pm::stay();
        self.stays.store(true, Relaxed);
        opts::end_of_report();
        println!("built {} 0", crate::internal::tell(last));
        for l in std::io::stdin().lines() {
            match l.as_deref() {
                Ok("build") => {
                    let start = std::time::Instant::now();
                    if plan_has_changed() {
                        println!("built {AGAIN} 0");
                        pm::end();
                        return AGAIN;
                    }
                    crate::codes::forget();
                    last = self.again(last);
                    opts::end_of_report();
                    let code = crate::internal::tell(last);
                    println!("built {code} {:.2}", start.elapsed().as_secs_f64() * 1e3);
                    if last == AGAIN {
                        pm::end();
                        return last;
                    }
                }
                Ok("memory") => memory(&self.ground),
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
        let way = match self.order {
            Order::Mixed(seed) => util::mix((seed as u64) << 32 | i as u64 + 1, 0x9E37_79B9_7F4A_7C15) as usize >> 8,
            _ => self.way.lock().unwrap()[i],
        };
        par::task((par::FIRST, way), move || self.front(i));
    }
    /// Reads crate `i`, or compiles it if it is a program.
    fn front(&'static self, i: usize) {
        let kind = self.all[i].kind;
        let began = self.now();
        let need = self.due.lock().unwrap()[i];
        let no = self.done[i].load(Acquire);
        let (what, r) = match kind {
            _ if need == Need::Bodies => ("bodies", caught(no, || self.check_some(i))),
            _ if need == Need::Link => ("link", caught(no, || self.link_again(i))),
            Kind::Lib => ("front", self.compile(i, true)),
            Kind::Program => ("program", self.compile(i, false)),
            Kind::Run => ("run", self.execute(i)),
            Kind::Old => ("old", self.hear_again(i)),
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
    /// Notes what the script of call `i` said when it ran.
    fn hear(&self, i: usize, said: &str) -> Result<(), Stop> {
        let c = &self.all[i];
        let out = c.env.vars.get("OUT_DIR").map_or("", |d| d);
        let told = Told::parse(said, std::path::Path::new(out), &c.words[0]).map_err(|e| {
            opts::error(&e.to_string(), "");
            Stop::Failed
        })?;
        *self.told[i].lock().unwrap() = Some(Arc::new(told));
        Ok(())
    }
    fn hear_again(&self, i: usize) -> Result<(), Stop> {
        let out = self.all[i].env.vars.get("OUT_DIR").map_or("", |d| d);
        let said = std::fs::read(format!("{out}/../output")).unwrap_or_default();
        self.hear(i, &String::from_utf8_lossy(&said))
    }
    /// Runs the program of call `i`. What it prints goes where cargo puts it.
    fn execute(&self, i: usize) -> Result<(), Stop> {
        let c = &self.all[i];
        let mut p = std::process::Command::new(&c.words[0]);
        let told = self.told_to(i);
        p.args(&c.words[1..]).envs(&c.env.vars).envs(told.1).current_dir(&c.env.dir);
        for (name, _) in c.env.vars.iter().filter(|x| x.1.contains("--jobserver-")) {
            match crate::jobs::flags(self.threads) {
                Some(flags) => p.env(name, flags),
                None => p.env_remove(name),
            };
        }
        let out = c.env.vars.get("OUT_DIR").cloned().unwrap_or_default();
        let _ = std::fs::create_dir_all(&out);
        let fails = |e: String| {
            opts::error(&format!("cannot run `{}`: {e}", c.words[0]), "");
            Stop::Failed
        };
        p.stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped());
        let r = util::start(&mut p)
            .and_then(|c| c.wait_with_output())
            .map_err(|e| fails(e.to_string()))?;
        if !r.status.success() {
            return Err(fails(format!("{}\n{}", r.status, String::from_utf8_lossy(&r.stderr))));
        }
        let _ = std::fs::write(format!("{out}/../output"), &r.stdout);
        self.hear(i, &String::from_utf8_lossy(&r.stdout))
    }
    fn table(&self, i: usize) -> Arc<G> {
        self.crates[i]
            .lock()
            .unwrap()
            .clone()
            .expect("a crate that is needed is not done")
    }
    /// Checks those bodies of library `i` that have changed.
    fn check_some(&self, i: usize) -> Result<(), Stop> {
        let l = self.fns[i].lock().unwrap().clone();
        crate::compile::check_some(&self.table(i), &l)?;
        // Else they are checked again the next time, whatever has changed then.
        self.fns[i].lock().unwrap().clear();
        // They may ask for other files now.
        Self::note_read(&self.table(i), &self.known(i).o)
    }
    fn link_again(&self, i: usize) -> Result<(), Stop> {
        drive::link_again(&self.table(i), &self.known(i).o, self.threads)
    }
    /// Writes down which files a library was read from, if somebody asks. That is known when its bodies are, too.
    fn note_read(g: &G, o: &opts::Opts) -> Result<(), Stop> {
        if o.dep.is_empty() {
            return Ok(());
        }
        std::fs::write(&o.dep, load::dep_info(g, &o.about)).map_err(|e| {
            opts::error(&format!("error writing dependencies to `{}`: {e}", o.dep), "");
            Stop::Failed
        })
    }
    /// Checks the bodies of crate `i`.
    fn check(&'static self, i: usize) {
        let g = self.table(i);
        let began = self.now();
        let known = self.known(i);
        match caught(g.win.no, || drive::check(&g, &known.o, self.threads).and_then(|()| Self::note_read(&g, &known.o)))
        {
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
    fn says() -> bool {
        static ON: OnceLock<bool> = OnceLock::new();
        *ON.get_or_init(|| std::env::var_os("PROJECT_LOG").is_some())
    }
    /// With `PROJECT_LOG=1`: what was done from when to when.
    fn say(&self, what: &str, i: usize, began: f64) {
        if Self::says() {
            let c = &self.all[i];
            let name = if c.kind.is_script() { &c.words[0] } else { &c.o.name };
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

/// The target of the first call in the plan at `path` that names one.
pub fn target_of(path: &str) -> Option<String> {
    let plan = std::fs::read_to_string(path).ok()?;
    let mut words = plan.lines().flat_map(|l| l.split('\x1f'));
    while let Some(word) = words.next() {
        if word == "--target" {
            return words.next().map(|t| t.to_string());
        }
        if let Some(target) = word.strip_prefix("--target=") {
            return Some(target.to_string());
        }
    }
    None
}
/// The place of each call among all by its names, from 1 on.
fn ranks(all: &[Call]) -> Vec<u32> {
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by_key(|i| {
        let o = &all[*i].o;
        (&o.name, &o.metadata, &o.rmeta, &o.rlib, &o.bin, *i)
    });
    let mut ranks = vec![0; all.len()];
    for (rank, i) in (1..).zip(order) {
        ranks[i] = rank;
    }
    ranks
}
/// The text of the plan when it was read.
static PLAN: OnceLock<String> = OnceLock::new();
/// Then all may be other crates: the process has to begin anew, as when its tables are full.
fn plan_has_changed() -> bool {
    let path = BEGAN.get().map(|b| &b.1);
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .is_some_and(|now| Some(&now) != PLAN.get())
}
/// Parts of the library that crates of the project name and nobody could know of before, with commas between them.
const PARTS: &str = "DERUST_PARTS";
/// What the environment said when the process began, which no macro or build script gets to see: the name of the
/// variable with the plan, that, and `PARTS`.
static BEGAN: OnceLock<(&str, String, String)> = OnceLock::new();
/// A crate names a part of the library that is not below the others, such as `test`. It would have to be there before
/// all of them: so the process begins anew with it. One that has built before says that by its code, as when its
/// tables are full. `None` if that is not what was missing.
#[cold]
fn with_more_of_std(is_first: bool) -> Option<i32> {
    let mut wanted = std::mem::take(&mut *crate::realstd::WANTED.lock().unwrap());
    wanted.sort_unstable();
    wanted.dedup();
    let (plan, path, had) = BEGAN.get()?;
    wanted.retain(|n| !had.split(',').any(|h| h == *n));
    if wanted.is_empty() {
        return None;
    }
    if !is_first {
        return Some(AGAIN);
    }
    let all: Vec<&str> = had.split(',').filter(|n| !n.is_empty()).chain(wanted).collect();
    let mut again = std::process::Command::new(std::env::current_exe().ok()?);
    again
        .args(std::env::args_os().skip(1))
        .env(plan, path)
        .env(PARTS, all.join(","));
    let e = std::os::unix::process::CommandExt::exec(&mut again);
    opts::error(&format!("cannot begin again with more of the library: {e}"), "");
    Some(1)
}
/// Does a program of the project have other checks for overflow and the like than the image of the library? All
/// programs share what is read of its bodies, so none may be one that the image has for its own checks.
static OTHER_CHECKS: AtomicBool = AtomicBool::new(false);
pub fn other_checks() -> bool {
    OTHER_CHECKS.load(Relaxed)
}
/// Do the crates of the project have different optimisations?
static MIXED_LEVELS: AtomicBool = AtomicBool::new(false);
/// The optimisations for the code of an instance, if they are not those of program `g`. As in rustc a fn without
/// parameters is made as its own crate says, wherever it is called; what is generic, as the program does that needs it,
/// but for what a closure of another crate is an argument of: only that crate can ask for it.
pub fn level_of(g: &G, ins: &Instance) -> Option<crate::opt::Opt> {
    if !MIXED_LEVELS.load(Relaxed) {
        return None;
    }
    let owner = if ins.args == crate::types::t::UNIT {
        library_of(g, g.fn_of(ins.f)?)
    } else {
        library_of_closures(g, ins.args)
    }?;
    (owner.opt != g.opt).then_some(owner.opt)
}
/// The library of the project that makes the code of `f`, if that has no parameters.
fn library_of(g: &G, f: FnId) -> Option<&G> {
    if g.fns[f].np != 0 {
        return None;
    }
    g.other_owner(f).filter(|owner| owner.win.no != 0)
}
/// The library in one of whose fns without parameters a closure is that `args` has in it.
fn library_of_closures(g: &G, args: Ty) -> Option<&G> {
    if !g.nature(args.base()).has_any(crate::types::Nature::CLOSURE) {
        return None;
    }
    let mut found = None;
    g.walk(args, &mut |t| {
        if let Tk::Closure(c, _) = g.tys[t.base()] {
            found = g.clos[c].within.peek().as_fn().and_then(|f| library_of(g, f));
        }
        found.is_some()
    });
    found
}
/// Do some crates of the project have checks for overflow, and others not? Then each fn says whether it has them.
static MIXED_CHECKS: AtomicBool = AtomicBool::new(false);
pub fn mixed_checks() -> bool {
    MIXED_CHECKS.load(Relaxed)
}
/// Has some crate of the project the checks of `ub_checks()`? Not if this is no project.
static UB_CHECKS: AtomicBool = AtomicBool::new(false);
pub fn has_ub_checks() -> bool {
    UB_CHECKS.load(Relaxed)
}
/// Reads the library and divides the tables.
fn project(mut all: Vec<Call>, o: &opts::Opts) -> Result<Project, String> {
    if let Some(c) = all.iter().find(|c| !c.kind.is_script() && c.o.target.name != o.target.name) {
        return Err(format!(
            "`{}` is for {}, and other crates of the project are for {}: that needs a library for each, which one \
             process does not have yet",
            c.o.name, c.o.target.name, o.target.name
        ));
    }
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
    for name in BEGAN.get().map_or("", |b| &b.2).split(',').filter(|n| !n.is_empty()) {
        if !more.iter().any(|m| m.0 == name) {
            more.push((name.into(), crate::realstd::more(name)?));
            if let Some(b) = crate::realstd::base_with(name) {
                base = Some(b?);
            }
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
    let of_code = |c: &&Call| !c.kind.is_script();
    let (lines, symbols) = (all.iter().any(|c| c.o.lines), all.iter().filter(of_code).any(|c| c.o.symbols));
    for c in &mut all {
        (c.o.lines, c.o.symbols) = (lines, symbols);
    }
    let blank = opts::Opts { externs: more, base, symbols, ..o.clone() };
    let (on, std, _) = drive::stand(&blank)?;
    let on = on.ok_or("a project needs the library")?;
    ON.store(true, Relaxed);
    let other = |c: &Call| c.kind == Kind::Program && crate::compile::has_other_checks(&c.o, on.bare());
    OTHER_CHECKS.store(all.iter().any(other), Relaxed);
    let mut wraps = all
        .iter()
        .filter(|c| !c.kind.is_script())
        .map(|c| c.o.opt.has(crate::opt::WRAP));
    let first = wraps.next();
    let asks = |c: &Call| !c.kind.is_script() && c.o.asserts && !c.o.routines;
    UB_CHECKS.store(all.iter().any(asks), Relaxed);
    let mut levels = all.iter().filter(|c| !c.kind.is_script()).map(|c| c.o.opt);
    let first_level = levels.next();
    MIXED_LEVELS.store(levels.any(|l| Some(l) != first_level), Relaxed);
    MIXED_CHECKS.store(wraps.any(|w| Some(w) != first), Relaxed);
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
    let ground = drive::once(Job {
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
        below: vec![],
        sees: Default::default(),
        env: None,
        debug: None,
        only_lib: true,
    })
    .map_err(|_| "cannot read the library")?;
    let sizes = sizes(&all);
    let rows = divide(&ground, &sizes).into_iter().map(AtomicUsize::new).collect();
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
        crates: all.iter().map(|_| Default::default()).collect(),
        ground,
        told: all.iter().map(|_| Default::default()).collect(),
        known: all.iter().map(|_| Default::default()).collect(),
        ranks: ranks(&all),
        order: o.body_order,
        time: o.time,
        threads: if o.threads == 0 { par::cores() } else { o.threads },
        users: Mutex::new(vec![vec![]; all.len()]),
        left: Default::default(),
        way: Default::default(),
        failed: Default::default(),
        files: all.iter().map(|_| Default::default()).collect(),
        ended: all.iter().map(|_| Default::default()).collect(),
        stays: Default::default(),
        due: Mutex::new(vec![Need::All; all.len()]),
        fns: all.iter().map(|_| Default::default()).collect(),
        rows,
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
    limits::begins_at(limits::Shared::Impls, 0);
    One::new(Lists {
        impls: Names::fixed(limits::end(limits::Shared::Impls)),
        lock: Default::default(),
    })
}
/// With `PROJECT_MEMORY=1`: how much memory each table has, and what else is large.
#[cfg(target_os = "linux")]
fn memory(g: &G) {
    use crate::{memory::Stretch, system};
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
    let kb = |l: Stretch| system::pages_there(l) * 4;
    let all: usize = l.iter().map(|x| x.2).sum();
    let mut out: Vec<(usize, String)> = vec![];
    macro_rules! tables { ($($f:ident)*) => { $(out.push((kb(g.$f.memory(g.$f.cap())), stringify!($f).into()));)* } }
    tables! { modules globs adts variants fields fns consts aliases traits atys titems timpls iitems bounds cands lib_impls tys
    impl_links item_links    tylist natures lay found offs lxi lxs clos states tsym patsym insts pbatch kinsts objs gbodies kbodies type_at calls objcode }
    out.push((kb(g.arena.memory(g.arena.len())), "arena (bodies)".into()));
    let toks = g.toks.memory();
    let own = (g.mac.space.next.0.load(Relaxed) - X0 as usize) * 4;
    out.push((kb(toks.cut(0, X0 as usize * 4)), "tokens of files".into()));
    out.push((kb(toks.cut(X0 as usize * 4, own)), "expansions".into()));
    out.push((kb(g.side.behind(X0 as usize).memory().cut(0, own)), "sides".into()));
    if !g.sources.is_empty() {
        out.push((kb(g.sources.memory().cut(0, own)), "sources".into()));
    }
    if !g.syms.places.1.is_empty() {
        out.push((kb(Stretch::of_atoms(g.syms.places.1)), "places".into()));
    }
    out.push((kb(g.src.memory().cut(0, load::MADE)), "text".into()));
    out.push((kb(Stretch::of_atoms(g.syms.blocks).cut(0, load::MADE / 16)), "blocks".into()));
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
