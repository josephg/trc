//! What is compiled on what: `drive` finds the images of the crates that this one may use, makes one with all of them
//! if there is none (`stand`), and calls `compile` as often as it takes: a crate may turn out to need more than was
//! there at first (`Stop::Again`, `Stop::More`).
use crate::lex::Token;
use crate::{
    arm64, cg, compile,
    glob::{self, *},
    image::{self, Crate, Image},
    inside, lex, load, opts, pm, realstd, subt, target, util, wasm, x64, INSIDE,
};
use std::collections::{hash_map::Entry, HashMap, HashSet};
use std::sync::Arc;

/// What to compile. `externs`: names and ids of the crates it may use, all in `base`. `given`: the text of its files,
/// if it was compiled before: then nothing is checked again. `assets`: see `G::assets`. `drops`: a method of core was
/// called that gives a value that needs drop, see `names_that_drop`.
#[derive(Clone)]
pub struct Job<'a> {
    pub o: &'a opts::Opts,
    pub base: Option<Arc<Image>>,
    pub externs: Vec<(String, u64)>,
    pub procs: Vec<pm::Lib>,
    pub given: Option<HashMap<String, &'static [u8]>>,
    pub assets: Vec<String>,
    pub drops: bool,
    /// See lenient.rs.
    pub lenient: bool,
    /// In a project: the crate below all, its part of the tables, and its environment.
    pub prev: Option<Arc<G>>,
    pub win: crate::shared::Window,
    /// The crates that it stands on, see `G::below`, and by their windows.
    pub below: Vec<Arc<G>>,
    pub sees: crate::shared::Sees,
    pub env: Option<&'static crate::project::Env>,
    /// See `G::debug`, if that is not what `o` says.
    pub debug: Option<bool>,
    /// Only what others need of a library: no file is written.
    pub only_lib: bool,
}

impl Job<'_> {
    /// Was this crate compiled before, so that nothing need be checked?
    pub fn trusted(&self) -> bool {
        self.given.is_some()
    }
}

pub fn drive(o: &opts::Opts) -> i32 {
    let mut o = std::borrow::Cow::Borrowed(o);
    loop {
        let mut on = stand(&o);
        let told = |e: &String| e.is_empty();
        while on.as_ref().is_err_and(|e| !told(e))
            && realstd::mended(o.base.as_deref().into_iter().chain(o.externs.iter().map(|e| &*e.1)))
        {
            on = stand(&o);
        }
        let r = on.map(|(base, externs, procs)| {
            run(Job {
                o: &o,
                base,
                externs,
                procs,
                given: None,
                assets: vec![],
                drops: false,
                lenient: false,
                prev: None,
                win: Default::default(),
                below: vec![],
                sees: Default::default(),
                env: None,
                debug: None,
                only_lib: false,
            })
        });
        let l = std::mem::take(&mut *realstd::WANTED.lock().unwrap());
        let spare = SPARE.take();
        if !spare.is_empty() {
            o.to_mut().externs.retain(|e| !spare.contains(&e.0));
        }
        let r = r.and_then(|r| {
            for n in l.into_iter().filter(|_| r == Err(Stop::More)) {
                o.to_mut().externs.push((n.into(), realstd::more(n)?));
                if let Some(b) = realstd::base_with(n) {
                    o.to_mut().base = Some(b?);
                }
            }
            Ok(r)
        });
        match r {
            Ok(Err(Stop::More)) => {}
            Ok(r) => return r.is_err() as i32,
            Err(e) => {
                if !e.is_empty() {
                    opts::error(&e, "");
                }
                return 1;
            }
        }
    }
}

fn run(mut j: Job) -> Result<(), Stop> {
    loop {
        let r = once(j.clone());
        let l = load::WANTED.with_borrow_mut(std::mem::take);
        // Each go knows more, so there is an end.
        match r {
            Err(Stop::Again) => {}
            Err(Stop::Lenient) => {
                j.lenient = true;
                crate::internal::errors_are_known();
            }
            _ => return r.map(|_| ()),
        }
        j.drops |= DROPS.replace(false);
        j.assets.extend(l);
    }
}

thread_local!(
    /// Did a body turn out to need `Job::drops`?
    pub static DROPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }
);

/// `extern crate test` needs the feature.
#[cold]
pub fn test_named(g: &G) {
    let Some(t) = g.syms.find("test") else { return };
    if g.mac.named.lock().unwrap().contains(&t) {
        return;
    }
    for i in 0..g.imports.len() {
        let im = &g.imports[i];
        if im.flags & glob::XCRATE != 0
            && im.sym == t
            && g.crates.iter().any(|c| c.metadata == "std" && c.name == "test")
        {
            fail(im.tok, "use of unstable library feature `test`");
        }
    }
}

/// Is there an `extern crate` for a crate of the library that is not there yet? Then another go has it, and any error
/// may be for want of it.
#[cold]
pub fn named(g: &G) -> bool {
    use lex::{k, kw, s};
    for c in g.files.own() {
        let l = g.toks_at(c.base, c.base + c.n);
        for w in l.windows(3) {
            if w[0] == kw(s::EXTERN)
                && w[1] == kw(s::CRATE)
                && w[2].kind() == k::IDENT
                && g.krate(g.root.peek(), w[2].payload()).is_none()
            {
                realstd::want(g.name(w[2].payload()));
            }
        }
    }
    lacking()
}

thread_local!(
    /// The crates of `--extern` that the program which this thread compiles does not need, see `superfluous`.
    pub static SPARE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(vec![]) }
);

/// Is the type at `errs` perhaps only open because of an impl in a crate that the program never names, as those of
/// cargo's `[dev-dependencies]`? rustc does not even load such a crate. Then another go is without these. `<test>` and
/// the like are for what the compiler adds.
#[cold]
pub fn superfluous(g: &G, o: &opts::Opts, errs: &[CompileError]) -> bool {
    // An open type may also have become one that a literal has by default, which then lacks a trait.
    let open =
        |e: &CompileError| e.msg.contains("type annotations needed") || e.code().is_some_and(|code| code == "E0277");
    if !errs.iter().any(open) {
        return false;
    }
    // The search for errors may have ended before all was looked up: what the text has may be named, too.
    let spare = without_mention(g, unnamed(g, o));
    let some = !spare.is_empty();
    SPARE.set(spare);
    some
}

/// Would the program be another one without the crates that it never names? They would bring a library with them, fns
/// that run before `main`, names for the linker or an allocator. Then another go is without these, too.
#[cold]
pub fn changed_by_unnamed(g: &G, o: &opts::Opts) -> bool {
    let spare = unnamed(g, o);
    if spare.is_empty() {
        return false;
    }
    let own = g.crates.last().unwrap();
    // All that a named one stands on is there, whoever else has it.
    let mut there: HashSet<u64> = HashSet::new();
    let mut due: Vec<&(String, u64)> = own.externs.iter().filter(|e| !spare.contains(&e.0)).collect();
    while let Some((_, id)) = due.pop() {
        if there.insert(*id) {
            due.extend(g.crates.iter().filter(|c| c.id == *id).flat_map(|c| &c.externs));
        }
    }
    let gone: Vec<&crate::Crate> = g
        .crates
        .iter()
        .filter(|c| c.metadata != "std" && c.id != own.id && !there.contains(&c.id))
        .collect();
    let is_gone = |module: u32| gone.iter().any(|c| c.root == g.crate_of(module));
    let module_of = |x: &LinkedBits| match x.get() {
        Linked::Fn(f) => g.fns[f].module,
        Linked::Static(c) => g.consts[c].module,
    };
    let matters = gone.iter().any(|c| !c.libs.is_empty())
        || g.exports.lock().unwrap().iter().any(|x| is_gone(module_of(&x.0)))
        || g.firsts.lock().unwrap().iter().any(|x| is_gone(g.consts[x.0].module));
    if matters {
        SPARE.set(spare);
    }
    matters
}

/// The names of the crates that were given to this one and that it has not looked for. If all of it has been read, it
/// doesn't name them: text that is left out by a `cfg`, or a macro that nobody calls, doesn't count.
fn unnamed(g: &G, o: &opts::Opts) -> Vec<String> {
    let krate = g.crates.last().unwrap();
    let given = krate.externs.iter().map(|e| &e.0);
    given
        .filter(|n| !n.starts_with('<') && o.externs.iter().any(|e| e.0 == **n))
        .filter(|n| !o.forced.contains(n) && !g.was_named(n))
        .cloned()
        .collect()
}

/// Those of `names` that neither the text of this crate has nor what macros made of it.
fn without_mention(g: &G, names: Vec<String>) -> Vec<String> {
    if names.is_empty() {
        return names;
    }
    let krate = g.crates.last().unwrap();
    let mut open: Vec<(u32, String)> = names
        .into_iter()
        .map(|n| (g.sym_of(&n, false) << 6 | lex::k::IDENT, n))
        .collect();
    let mut look = |a: u32, b: u32| {
        for t in g.toks_at(a, b) {
            if let Some(i) = open.iter().position(|x| x.0 == *t) {
                open.swap_remove(i);
            }
        }
    };
    for c in g.files.own().iter().filter(|c| c.base >= krate.tok) {
        look(c.base, c.base + c.n);
    }
    for (s, e) in g.expansions() {
        look(s, e);
    }
    open.into_iter().map(|x| x.1).collect()
}

pub fn lacking() -> bool {
    !realstd::WANTED.lock().unwrap().is_empty()
}

/// Why `compile` has written nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stop {
    /// There are errors, and they have been told.
    Failed,
    /// Bodies needed files that were not read before, `load::WANTED`, or `DROPS`: the next go begins with them.
    Again,
    /// In a project: a body of another crate is wrong. That crate tells it, when it is checked.
    Elsewhere,
    /// There is an error in a declaration, and it has not been told: the next go finds all others.
    Lenient,
    /// In a project: it has more rows than it was given. The next go has more.
    Room,
    /// It needs crates of the library that are not there, `realstd::WANTED`, or is to go without some, `SPARE`.
    More,
}

/// The crate, for those of a project that stand on it.
pub fn once(j: Job) -> Result<Arc<G>, Stop> {
    show(false);
    let r = once1(j);
    if !crate::project::on() {
        pm::end();
    }
    r
}

/// Checks the bodies of `g`, a library of a project that has been read, and tells what is wrong in them.
pub fn check(g: &G, o: &opts::Opts, threads: usize) -> Result<(), Stop> {
    match o.target.arch {
        target::Arch::Arm64 => compile::check::<cg::Cg<arm64::Arm64>>(g, o, threads),
        target::Arch::X64 => compile::check::<cg::Cg<x64::X64>>(g, o, threads),
        target::Arch::Wasm32 => compile::check::<wasm::Wasm>(g, o, threads),
    }
}

/// See `compile::link_again`.
pub fn link_again(g: &G, o: &opts::Opts, threads: usize) -> Result<(), Stop> {
    match o.target.arch {
        target::Arch::Arm64 => compile::link_again::<cg::Cg<arm64::Arm64>>(g, o, threads),
        target::Arch::X64 => compile::link_again::<cg::Cg<x64::X64>>(g, o, threads),
        target::Arch::Wasm32 => compile::link_again::<wasm::Wasm>(g, o, threads),
    }
}

fn once1(j: Job) -> Result<Arc<G>, Stop> {
    match j.o.target.arch {
        target::Arch::Arm64 => compile::<cg::Cg<arm64::Arm64>>(j),
        target::Arch::X64 => compile::<cg::Cg<x64::X64>>(j),
        target::Arch::Wasm32 => compile::<wasm::Wasm>(j),
    }
}

/// Where to keep an image that can be made again: at `dir`, or where one may always write, if nobody else has put
/// something there.
pub fn places(dir: &str, name: &str) -> impl Iterator<Item = std::path::PathBuf> {
    use std::os::unix::fs::MetadataExt;
    extern "C" {
        fn geteuid() -> u32;
    }
    [std::path::Path::new(dir).join(name), std::env::temp_dir().join(name)]
        .into_iter()
        .filter(|p| std::fs::symlink_metadata(p).map_or(true, |m| m.is_file() && m.uid() == unsafe { geteuid() }))
}

extern "C" {
    fn flock(f: i32, how: i32) -> i32;
}

/// The right to make the image `p`. cargo starts the tests of a crate all at once, and each would make the same images:
/// so one does, and the others wait for it. The system lets the next one in if a compiler dies.
struct Maker {
    lock: Option<std::fs::File>,
    path: std::path::PathBuf,
}

impl Maker {
    /// Waits until nobody else makes `p`, who then may have made it. Where a file cannot be locked it goes without.
    fn of(p: &std::path::Path) -> Maker {
        use std::os::fd::AsRawFd;
        let mut path = p.as_os_str().to_owned();
        path.push(".lock");
        let lock = std::fs::File::options().create(true).append(true).open(&path).ok();
        if let Some(f) = &lock {
            while unsafe { flock(f.as_raw_fd(), 2) } != 0
                && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {}
        }
        Maker { lock, path: path.into() }
    }
}

impl Drop for Maker {
    /// The image is there before the file goes, so who comes later needs no lock; who waits still has the file open.
    fn drop(&mut self) {
        if self.lock.is_some() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Gives the image `new` the name `p`, or takes what another compiler has put there meanwhile: a library may already
/// stand on that one, and threads make each a little different.
fn settled(
    new: &str,
    p: &std::path::Path,
    good: impl Fn(&std::path::Path) -> Option<Arc<Image>>,
) -> Option<Arc<Image>> {
    use std::os::fd::AsRawFd;
    // One at a time in this directory, for as long as it takes to look; where that does not work it goes without.
    let dir = p.parent().and_then(|d| {
        std::fs::File::open(if d.as_os_str().is_empty() {
            std::path::Path::new(".")
        } else {
            d
        })
        .ok()
    });
    if let Some(d) = &dir {
        unsafe { flock(d.as_raw_fd(), 2) };
    }
    if let Some(x) = good(p) {
        let _ = std::fs::remove_file(new);
        return Some(x);
    }
    image::renamed(new);
    if std::fs::rename(new, p).is_err() {
        let _ = std::fs::remove_file(new);
        return None;
    }
    good(p)
}

/// The message for two libraries that stand on different versions of `name`, at the `extern crate` of one of them if
/// there is one.
#[cold]
fn versions(o: &opts::Opts, name: &str, a: &Image, b: &Image) -> String {
    let both = format!("`{}` and `{}`: compile what depends on it again", a.path, b.path);
    let users: Vec<&str> = [a, b].iter().map(|m| &m.krate().name[..]).filter(|n| *n != name).collect();
    let what = match users.first() {
        Some(n) => format!("found possibly newer version of crate `{name}` which `{n}` depends on"),
        None => format!("multiple candidates for `rlib` dependency `{name}` found: {both}"),
    };
    let text = std::fs::read_to_string(&o.input).unwrap_or_default();
    let named = |l: &str| {
        l.trim_start().strip_prefix("extern crate ").is_some_and(|r| {
            let n = r.split(|c: char| !c.is_alphanumeric() && c != '_').next();
            if users.is_empty() {
                n == Some(name)
            } else {
                n.is_some_and(|n| users.contains(&n))
            }
        })
    };
    match text.lines().position(named) {
        Some(i) => format!("{what}\n --> {}:{}:1", o.input, i + 1),
        None => what,
    }
}

/// The image that has only crates of others and the most of them, and which of `all` are not to go below: those of the
/// user, and what needs them. None if that leaves more text to compile after an edit than `most`, the image with the
/// most crates.
fn lower<'a>(l: &'a [Arc<Image>], most: &Image, all: &[(&Image, &Image)]) -> Option<(&'a Arc<Image>, HashSet<u64>)> {
    let mut late = HashSet::new();
    for (m, _) in all {
        let c = m.krate();
        if !c.outer || c.externs.iter().any(|e| late.contains(&e.1)) {
            late.insert(c.id);
        }
    }
    let is_late = |m: &Image| late.contains(&m.krate().id);
    let text = |f: &dyn Fn(&Image) -> bool| all.iter().filter(|x| f(x.0)).map(|x| x.0.size()).sum::<u64>();
    let inside: HashSet<u64> = most.row().iter().map(|m| m.krate().id).collect();
    if text(&is_late) >= text(&|m| !inside.contains(&m.krate().id)) {
        return None;
    }
    // What is below the lowest late one in each row.
    let early = l
        .iter()
        .filter_map(|m| m.down().fold(None, |x, m| if is_late(m) { None } else { x.or(Some(m)) }))
        .max_by_key(|m| m.count())?;
    Some((early, late))
}

/// The image that has all crates that this one may use, and their names and ids. If there is none yet, it is made: on
/// the one with the most crates or that of `lower`, the others are compiled again, up to their signatures, from the
/// text in the other images. It stays next to the libraries for the next time: those of the user, as what lies beside
/// the library of Rust is there for all projects, and one would replace what the libraries of another stand on. Crates
/// of macros are in none, they come as they are.
#[allow(clippy::type_complexity)]
pub fn stand(o: &opts::Opts) -> Result<(Option<Arc<Image>>, Vec<(String, u64)>, Vec<pm::Lib>), String> {
    let mut l: Vec<Arc<Image>> = vec![];
    let mut open = |p: &str| -> Result<usize, String> {
        if let Some(i) = l.iter().position(|x| x.path == p) {
            return Ok(i);
        }
        l.push(image::open(p, o.target)?);
        Ok(l.len() - 1)
    };
    let (mut externs, mut procs) = (vec![], vec![]);
    if let Some(p) = &o.base {
        open(p)?;
    }
    for (n, p) in &o.externs {
        match open(p) {
            Ok(i) => externs.push((n.clone(), i)),
            Err(e) => procs.push(pm::open(n, p).ok_or(e)?),
        }
    }
    if l.is_empty() {
        return Ok((None, vec![], procs));
    }
    let mut externs: Vec<(String, u64)> = externs.into_iter().map(|(n, i)| (n, l[i].krate().id)).collect();
    // Not what only std is made of.
    if o.base.is_some() {
        let row = l[0].row();
        let k = if inside() {
            0
        } else {
            row.iter().position(|m| m.krate().name == "std").map_or(0, |i| i + 1)
        };
        for m in &row[k..] {
            let c = m.krate();
            if (k == 0 || c.metadata != "std") && !externs.iter().any(|e| e.0 == c.name) {
                externs.push((c.name.clone(), c.id));
            }
        }
    }
    // In an order in which each comes after what it needs.
    let mut all: Vec<(&Image, &Image)> = vec![];
    let (mut seen, mut at) = (HashSet::new(), HashMap::new());
    for m in &l {
        for x in m.row() {
            if !seen.insert(x as *const Image) {
                continue;
            }
            let c = x.krate();
            match at.entry((&c.name, &c.metadata)) {
                Entry::Vacant(e) => {
                    e.insert(all.len());
                    all.push((x, m));
                }
                Entry::Occupied(e) => {
                    let y = all[*e.get()];
                    if y.0.krate().id != c.id {
                        return Err(versions(o, &c.name, y.1, m));
                    }
                }
            }
        }
    }
    if let Some(m) = l.iter().find(|m| m.count() == all.len()) {
        return Ok((Some(m.clone()), externs, procs));
    }
    // Where the images on `on` lie, and the lines that name them.
    let folder = |on: &Arc<Image>| {
        let m = std::iter::once(on)
            .chain(l.iter())
            .filter(|m| m.krate().metadata != "std")
            .max_by_key(|m| m.count())
            .unwrap_or(on);
        std::path::Path::new(&m.path)
            .parent()
            .map_or(String::new(), |p| p.to_string_lossy().into_owned())
    };
    let line = |c: &Crate| {
        format!("{} {}{}\n", c.name, c.metadata, c.procs.iter().map(|x| format!(" {}", x.1)).collect::<String>())
    };
    let file = |names: &[String]| format!("derust-set-{:016x}.img", image::hash(names.concat().as_bytes()));
    let fits = |p: &std::path::Path, c: &Crate, on: &Image| {
        image::open(&p.to_string_lossy(), o.target)
            .ok()
            .filter(|x| x.krate().id == c.id && x.is_on(on))
    };
    let mut cur = l.iter().max_by_key(|m| m.count()).unwrap().clone();
    // The first time as little as can be is compiled again. If what was made then no longer fits, something below was
    // edited, and will be again: from then on the crates of the user, and what needs them, lie on top, so that an edit
    // does not make all others be put together again. Programs are the same either way.
    if let Some((early, late)) = lower(&l, &cur, &all) {
        let row = cur.row();
        let mut names: Vec<String> = row.iter().map(|m| line(m.krate())).collect();
        let dir = folder(&cur);
        // The first one stands on what may have been edited, and those of the user may have been themselves.
        let edited = all
            .iter()
            .map(|x| x.0.krate())
            .filter(|c| row.iter().all(|m| m.krate().id != c.id))
            .enumerate()
            .any(|(i, c)| {
                names.push(line(c));
                let old = |p: &std::path::Path| {
                    if i == 0 {
                        fits(p, c, &cur).is_none()
                    } else {
                        image::open(&p.to_string_lossy(), o.target).map_or(true, |x| x.krate().id != c.id)
                    }
                };
                (i == 0 || late.contains(&c.id))
                    && places(&dir, &file(&names)).into_iter().any(|p| p.exists() && old(&p))
            });
        if edited {
            cur = early.clone();
            all.sort_by_key(|x| late.contains(&x.0.krate().id));
        }
    }
    let dir = folder(&cur);
    let mut names: Vec<String> = cur.row().iter().map(|m| line(m.krate())).collect();
    let mut ids: HashSet<u64> = cur.row().iter().map(|m| m.krate().id).collect();
    for (m, _) in &all {
        let c = m.krate();
        if !ids.insert(c.id) {
            continue;
        }
        names.push(line(c));
        // An older one, of crates with these names, is replaced.
        let name = file(&names);
        let good = |p: &std::path::Path| fits(p, c, &cur);
        let mut found = None;
        for p in places(&dir, &name) {
            found = good(&p);
            if found.is_some() {
                break;
            }
            let _maker = Maker::of(&p);
            found = good(&p);
            if found.is_some() {
                break;
            }
            let (input, mut given) = m.sources();
            given.insert(pm::VARS.into(), c.vars.clone().leak().as_bytes());
            let o = opts::Opts {
                input,
                name: c.name.clone(),
                metadata: c.metadata.clone(),
                edition: c.edition.clone(),
                cfgs: c.cfgs().map(String::from).collect(),
                outer: c.outer,
                remap: c.remap.clone(),
                libs: c.libs.clone(),
                lib: true,
                procmac: false,
                test: false,
                base: None,
                externs: vec![],
                bin: String::new(),
                rmeta: String::new(),
                dep: String::new(),
                time: false,
                map: false,
                rlib: format!("{}.{}-0", p.display(), std::process::id()),
                ..o.clone()
            };
            let procs = c
                .procs
                .iter()
                .map(|(n, p)| {
                    pm::locate(p)
                        .and_then(|p| pm::open(n, &p))
                        .ok_or_else(|| format!("the crate of macros `{p}` is missing"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            // One of the library may do what others may not, also here.
            let old = INSIDE.swap(c.metadata == "std", std::sync::atomic::Ordering::Relaxed);
            let maps = util::maps();
            let r = run(Job {
                o: &o,
                base: Some(cur.clone()),
                externs: c.externs.clone(),
                procs,
                given: Some(given),
                assets: vec![],
                drops: false,
                lenient: false,
                prev: None,
                win: Default::default(),
                below: vec![],
                sees: Default::default(),
                env: None,
                debug: None,
                only_lib: false,
            });
            INSIDE.store(old, std::sync::atomic::Ordering::Relaxed);
            // A large program does this for a hundred crates.
            util::give_back(maps);
            if r == Err(Stop::Failed) {
                return Err(String::new());
            }
            if r.is_ok() {
                found = settled(&o.rlib, &p, &good);
                subt("image opened");
            }
            if found.is_some() {
                break;
            }
        }
        cur = found.ok_or_else(|| format!("cannot put crate `{}` and `{}` together", c.name, cur.path))?;
    }
    Ok((Some(cur), externs, procs))
}
