mod arm64;
mod arrays;
mod asm;
mod asm_arm;
mod asm_att;
mod asm_x86;
mod attr;
mod attrform;
mod cabi;
mod ceval;
mod cfg;
mod cg;
mod checkcfg;
mod collect;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod crash;
/// Elsewhere a crash explains nothing.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
mod crash {
    pub fn explain(_: &[String]) {}
    pub fn look_up(_: &str) {}
}
mod crowd;
mod ctypes;
mod cycles;
mod dead;
mod dump;
mod elf;
mod features;
mod flat;
mod fx;
mod glob;
mod heap;
mod image;
mod imports;
mod inline;
mod ir;
mod known;
mod layout;
mod lex;
mod life;
mod lines;
mod link;
mod linkargs;
mod lint;
mod load;
mod mac;
mod macho;
mod mention;
mod metavars;
mod neon;
mod nudge;
mod objs;
mod opt;
mod opts;
mod order;
mod outlive;
mod par;
mod places;
mod pm;
mod pre;
mod realstd;
mod reflect;
#[rustfmt::skip] // generated
mod routines;
mod sha;
mod simdcheck;
mod spelling;
mod sse;
mod stdpack;
mod stores;
mod symbols;
mod target;
mod transmute;
#[rustfmt::skip] // generated
mod unicode;
mod forms;
mod uncalled;
mod unwind;
mod used;
mod util;
mod v128;
mod verify;
mod wasm;
mod wasmlink;
mod words;
mod x64;
use cg::Gen;
use glob::*;
use image::{Crate, Image};
use load::X0;
use par::par;
use std::collections::{hash_map::Entry, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use util::*;

#[global_allocator]
static HEAP: heap::Global = heap::Global;
fn main() {
    #[cfg(target_os = "linux")]
    util::no_page();
    util::strict();
    let args: &'static [String] = std::env::args().skip(1).collect::<Vec<_>>().leak();
    crash::explain(args);
    #[cfg(target_os = "linux")]
    if args.len() > 16 {
        util::many_files();
    }
    let o = opts::parse(args);
    // Never unwind, drop or free anything on the way out.
    let code = std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || -> i32 {
            par::low(64 << 20);
            let mut c = 0;
            for _ in 0..o.reps {
                c = drive(&o);
            }
            util::end(c)
        })
        .unwrap()
        .join()
        .unwrap_or(101);
    std::process::exit(code);
}
/// For each fn `rt_..`: its name, code, signature on wasm, and relocations, whose targets are such fns too, or the
/// panic routine.
fn print_routines<C: Gen>(g: &G, cgs: &[C], batches: &[link::Batch], fnpos: &VArr<(u32, u32)>) {
    let l: Vec<usize> = (g.base.fns as usize..g.fns.len())
        .filter(|f| g.fns[*f].body != 0 && g.name(g.fns[*f].name).starts_with("rt_"))
        .collect();
    println!("{} {}", g.target.arch as u32, l.len());
    for &f in &l {
        let (i, s) = fnpos[f];
        let b = batches[i as usize];
        let c = &cgs[b.worker as usize];
        let e = (b.f0..b.f1)
            .filter(|x| g.fns[*x as usize].body != 0)
            .map(|x| fnpos[x as usize].1)
            .filter(|x| *x > s)
            .min()
            .unwrap_or(b.end);
        let hex: String = unsafe { std::slice::from_raw_parts(c.code().p.add(s as usize), (e - s) as usize) }
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect();
        let rel: Vec<String> = c.relocs()[b.r0 as usize..b.r1 as usize]
            .iter()
            .filter(|r| (s..e).contains(&r.at))
            .map(|r| {
                format!(
                    "{}:{}",
                    r.at - s,
                    if r.target == cg::RPANIC {
                        NONE
                    } else {
                        {
                            let t = if r.target & RINST != 0 {
                                g.insts[(r.target & (RINST - 1)) as usize].f - FRT
                            } else {
                                NONE
                            };
                            l.iter().position(|x| {
                                if t != NONE {
                                    g.name(g.fns[*x].name)[3..] == *routines::NAMES[t as usize]
                                } else {
                                    *x == r.target as usize
                                }
                            })
                        }
                        .unwrap_or_else(|| {
                            panic!("a routine may only call others: {:x} in {}", r.target, g.name(g.fns[f].name))
                        }) as u32
                    }
                )
            })
            .collect();
        println!(
            "{} {} {} {} {} {}",
            g.name(g.fns[f].name),
            hex,
            c.sig_at(s),
            rel.join(","),
            c.sites().up_of(s),
            c.unw().word_of(s)
        );
    }
}
/// What to compile. `externs`: names and ids of the crates it may use, all in `base`. `given`: the text of its files,
/// if it was compiled before: then nothing is checked again. `assets`: see `G::assets`. `drops`: a method of core was
/// called that gives a value that needs drop, see `names_that_drop`.
#[derive(Clone)]
struct Job<'a> {
    o: &'a opts::Opts,
    base: Option<Arc<Image>>,
    externs: Vec<(String, u64)>,
    procs: Vec<pm::Lib>,
    given: Option<HashMap<String, &'static [u8]>>,
    assets: Vec<String>,
    drops: bool,
}
fn drive(o: &opts::Opts) -> i32 {
    let mut o = std::borrow::Cow::Borrowed(o);
    loop {
        let mut on = stand(&o);
        while on.is_err() && realstd::mended(o.base.as_deref().into_iter().chain(o.externs.iter().map(|e| &*e.1))) {
            on = stand(&o);
        }
        let r = on.map(|(base, externs, procs)| {
            run(Job { o: &o, base, externs, procs, given: None, assets: vec![], drops: false })
        });
        let l = std::mem::take(&mut *realstd::WANTED.lock().unwrap());
        let spare = std::mem::take(&mut *SPARE.lock().unwrap());
        if !spare.is_empty() {
            o.to_mut().externs.retain(|e| !spare.contains(&e.0));
        }
        let r = r.and_then(|r| {
            for n in l.into_iter().filter(|_| r == MORE) {
                o.to_mut().externs.push((n.into(), realstd::more(n)?));
                if let Some(b) = realstd::base_with(n) {
                    o.to_mut().base = Some(b?);
                }
            }
            Ok(r)
        });
        match r {
            Ok(MORE) => {}
            Ok(r) => return r,
            Err(e) => {
                if !e.is_empty() {
                    opts::error(&e, "");
                }
                return 1;
            }
        }
    }
}
fn run(mut j: Job) -> i32 {
    loop {
        let r = once(j.clone());
        let l = std::mem::take(&mut *load::WANTED.lock().unwrap());
        // Each go knows more, so there is an end.
        if r != AGAIN {
            return r;
        }
        j.drops |= DROPS.swap(false, Relaxed);
        j.assets.extend(l);
    }
}
/// Did a body turn out to need `Job::drops`?
pub static DROPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// `extern crate test` needs the feature.
#[cold]
fn test_named(g: &G) {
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
fn named(g: &G) -> bool {
    use lex::{k, kw, s};
    for c in g.files.own() {
        let l = g.toks_at(c.base, c.base + c.n);
        for w in l.windows(3) {
            if w[0] == kw(s::EXTERN)
                && w[1] == kw(s::CRATE)
                && w[2] & 63 == k::IDENT
                && g.krate(*g.root, w[2] >> 6) == 0
            {
                realstd::want(g.name(w[2] >> 6));
            }
        }
    }
    lacking()
}
/// The crates of `--extern` that a program does not need, see `superfluous`.
static SPARE: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
/// Is the type at `errs` perhaps only open because of an impl in a crate that the program never names, as those of
/// cargo's `[dev-dependencies]`? rustc does not even load such a crate. Then another go is without these. `<test>` and
/// the like are for what the compiler adds.
#[cold]
fn superfluous(g: &G, o: &opts::Opts, errs: &[CompileError]) -> bool {
    // An open type may also have become one that a literal has by default, which then lacks a trait.
    if !errs
        .iter()
        .any(|e| ["type annotations needed", "the trait bound"].iter().any(|m| e.msg.contains(m)))
    {
        return false;
    }
    let krate = g.crates.last().unwrap();
    let names: Vec<&String> = krate
        .externs
        .iter()
        .map(|e| &e.0)
        .filter(|n| !n.starts_with('<') && o.externs.iter().any(|e| e.0 == **n))
        .collect();
    if names.is_empty() {
        return false;
    }
    let mut open: Vec<(u32, &String)> = names
        .into_iter()
        .map(|n| (g.sym_of(n, false) << 6 | lex::k::IDENT, n))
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
    look(krate.xtok, (g.mac.xnext.0.load(Relaxed) as u32).max(krate.xtok));
    *SPARE.lock().unwrap() = open.into_iter().map(|x| x.1.clone()).collect();
    !SPARE.lock().unwrap().is_empty()
}
fn lacking() -> bool {
    !realstd::WANTED.lock().unwrap().is_empty()
}
/// What `compile` returns if bodies needed files that were not read before, or `DROPS`.
const AGAIN: i32 = -1;
/// The same if it needs crates of the library that are not there: `realstd::WANTED`.
const MORE: i32 = -2;
fn once(j: Job) -> i32 {
    show(false);
    let r = once1(j);
    pm::end();
    r
}
fn once1(j: Job) -> i32 {
    match j.o.target.arch {
        target::Arch::Arm64 => compile::<cg::Cg<arm64::Arm64>>(j),
        target::Arch::X64 => compile::<cg::Cg<x64::X64>>(j),
        target::Arch::Wasm32 => compile::<wasm::Wasm>(j),
    }
}
/// Where to keep an image that can be made again: at `dir`, or where one may always write, if nobody else has put
/// something there.
fn places(dir: &str, name: &str) -> impl Iterator<Item = std::path::PathBuf> {
    use std::os::unix::fs::MetadataExt;
    extern "C" {
        fn geteuid() -> u32;
    }
    [std::path::Path::new(dir).join(name), std::env::temp_dir().join(name)]
        .into_iter()
        .filter(|p| std::fs::symlink_metadata(p).map_or(true, |m| m.is_file() && m.uid() == unsafe { geteuid() }))
}
/// Gives the image `new` the name `p`, or takes what another compiler has put there meanwhile: a library may already
/// stand on that one, and threads make each a little different.
fn settled(
    new: &str,
    p: &std::path::Path,
    good: impl Fn(&std::path::Path) -> Option<Arc<Image>>,
) -> Option<Arc<Image>> {
    use std::os::fd::AsRawFd;
    extern "C" {
        fn flock(f: i32, how: i32) -> i32;
    }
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
        Some(n) => format!("found possibly newer version of crate `{name}` which `{n}` depends on, in {both}"),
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
fn lower<'a>(
    l: &'a [Arc<Image>],
    most: &Image,
    all: &[(&Image, &Image)],
) -> Option<(&'a Arc<Image>, std::collections::HashSet<u64>)> {
    let mut late = std::collections::HashSet::new();
    for (m, _) in all {
        let c = m.krate();
        if !c.outer || c.externs.iter().any(|e| late.contains(&e.1)) {
            late.insert(c.id);
        }
    }
    let is_late = |m: &Image| late.contains(&m.krate().id);
    let text = |f: &dyn Fn(&Image) -> bool| all.iter().filter(|x| f(x.0)).map(|x| x.0.size()).sum::<u64>();
    let inside: std::collections::HashSet<u64> = most.row().iter().map(|m| m.krate().id).collect();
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
fn stand(o: &opts::Opts) -> Result<(Option<Arc<Image>>, Vec<(String, u64)>, Vec<pm::Lib>), String> {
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
    let (mut seen, mut at) = (std::collections::HashSet::new(), HashMap::new());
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
    let mut ids: std::collections::HashSet<u64> = cur.row().iter().map(|m| m.krate().id).collect();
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
            });
            INSIDE.store(old, std::sync::atomic::Ordering::Relaxed);
            // A large program does this for a hundred crates.
            util::give_back(maps);
            if r == 0 {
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

/// Sets the prelude to that of `edition`.
pub fn prelude_of(g: &G, edition: &str) {
    let m = |m: u32, n: &str| g.syms.find(n).map_or(0, |s| di(g.lookup(m, s, 0)) as u32);
    let list = |root: u32| match m(root, "prelude") {
        0 => None,
        p => Some(["rust_2015", "rust_2018", "rust_2021", "rust_2024"].map(|x| m(p, x))),
    };
    if let Some(l) = list(g.core.0) {
        (*g.prelc.get_mut(), *g.prels.get_mut()) = (l, l);
    }
    // The real std is a crate of its own.
    let std = g.names.get(0, lex::s::STD).ty;
    if std != 0 && di(std) as u32 != g.core.0 {
        if let Some(l) = list(di(std) as u32) {
            *g.prels.get_mut() = l;
        }
    }
    // It says `no_std` and brings in its own.
    if std == mkdef(d::MOD, *g.root) {
        g.mac.feats.fetch_and(!mac::NOSTD, Relaxed);
    }
    *g.prel.get_mut() = if g.feat(mac::NOSTD) { &g.prelc } else { &g.prels }[edition_ix(edition)];
    let p = g.prelc[3];
    *g.intrm.get_mut() = if p == 0 { NONE } else { m(g.core.0, "intrinsics") };
}
/// Finds what the compiler must know of core.
fn lang_items(g: &G) {
    prelude_of(g, "2021");
    for i in g.base.fns as usize..g.fns.len() {
        let f = g.fns.at(i);
        if f.intr != 0 {
            continue;
        }
        f.intr = match (g.name(g.modules[f.module as usize].name), g.name(f.name)) {
            // Of core, whose bodies ask a constant for it.
            ("mem", "size_of") if f.self_ty == NONE => intr::SIZE,
            ("mem", "align_of") if f.self_ty == NONE => intr::ALIGN,
            ("mem", "needs_drop") if f.self_ty == NONE => intr::NEEDS_DROP,
            // `new_unchecked` is none of them, for its check. No types are known here yet.
            ("non_null" | "unique", n) => match n {
                "as_ptr" | "cast" | "from_ref" | "from_mut" | "from" | "from_non_null" => intr::WORD,
                // that of `NonNull<[T]>` has two words
                "as_non_null_ptr" if g.name(g.modules[f.module as usize].name) == "unique" => intr::WORD,
                "as_ref" | "as_mut" => intr::WORDAT,
                "add" | "offset" => intr::WORDADD,
                "eq" => intr::WORDEQ,
                _ => 0,
            },
            ("atomic", "load") => intr::OLOAD,
            ("atomic", "store") => intr::OSTORE,
            ("atomic", "compare_exchange" | "compare_exchange_weak") => intr::OCAS,
            ("atomic", "update" | "try_update" | "fetch_update") => intr::OUPDATE,
            ("atomic", "fence" | "compiler_fence") => intr::OFENCE,
            ("intrinsics_", "attempt") => intr::TRY,
            ("panicking", "panic_fmt") => intr::PANICF,
            ("ptr", "drop_glue") if f.self_ty == NONE => intr::DROP,
            ("intrinsics_", "stop") => intr::HALT,
            ("intrinsics_", "nowhere") => intr::NOWHERE,
            ("intrinsics_", "aggregate_raw_ptr") => intr::PAIR,
            ("intrinsics_", "ptr_metadata") => intr::META,
            ("intrinsics_", "locate") => intr::LOCATE,
            ("intrinsics_", "caller_location") | ("location", "caller") => intr::CALLER,
            ("intrinsics" | "intrinsics_", _) if f.self_ty == NONE => intr::OTHER,
            ("simd_", n) if f.self_ty == NONE && n.starts_with("simd_") => intr::OTHER,
            _ => 0,
        };
    }
    let l = g.lang.get_mut();
    // Fns, by name.
    for i in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[i];
        if matches!(g.name(g.modules[f.module as usize].name), "imp" | "pers_") {
            if let Some(k) = g
                .name(f.name)
                .strip_prefix("__")
                .and_then(|n| LANGS.iter().position(|x| *x == n))
            {
                l[k] = i as u32;
            }
        }
    }
    for i in 0..g.traits.len() {
        let t = &g.traits[i];
        if t.lang != 0 {
            l[t.lang as usize - 1] = i as u32;
        }
    }
    for i in 0..g.adts.len() {
        let t = &g.adts[i];
        if t.lang != 0 {
            l[t.lang as usize - 1] = i as u32;
        }
    }
    // Core has no attribute for these.
    let at = |m: u32, n: &str, ns| g.syms.find(n).map_or(0, |s| g.lookup(m, s, ns));
    for (la, m, n) in BY_PATH {
        if l[la as usize] != 0 {
            continue;
        }
        let m = at(g.core.0, m, 0);
        let x = if dk(m) == d::MOD { at(di(m) as u32, n, 0) } else { 0 };
        l[la as usize] = match dk(x) {
            d::TRAIT => di(x) as u32,
            d::TYPE => adt_no(g, di(x) as u32).unwrap_or(0),
            _ => 0,
        };
    }
}
/// What the compiler must know and rustc finds by other means: module and name.
const BY_PATH: [(La, &str, &str); 12] = [
    (La::NON_NULL, "ptr", "NonNull"),
    (La::DISPLAY, "fmt", "Display"),
    (La::LOWER_HEX, "fmt", "LowerHex"),
    (La::UPPER_HEX, "fmt", "UpperHex"),
    (La::OCTAL, "fmt", "Octal"),
    (La::BINARY, "fmt", "Binary"),
    (La::LOWER_EXP, "fmt", "LowerExp"),
    (La::UPPER_EXP, "fmt", "UpperExp"),
    (La::POINTER, "fmt", "Pointer"),
    (La::FORMATTER, "fmt", "Formatter"),
    (La::FMT_ERROR, "fmt", "Error"),
    (La::NON_ZERO, "num", "NonZero"),
];
/// Makes the headers of derived impls: trait and type, one fn without tokens, and a bound for each parameter.
/// Those of a crate that uses `derive_const` count as `const`, also where it says `derive`.
fn derives(g: &'static G) {
    let n: u32 = (g.base.adts as usize..g.adts.len())
        .map(|i| (g.adts[i].der & 127).count_ones())
        .sum();
    g.names.get_mut().reserve(n as usize);
    let hasher = g.syms.find("Hasher").map_or(0, |s| {
        let h = g.syms.find("hash").unwrap();
        di(g.lookup(di(g.lookup(g.core.0, h, 0)) as u32, s, 0))
    }) as u32;
    // In core most are `derive_const`; programs without the feature are kept from them in `const_call`.
    let dconst = g.feat(mac::DERIVEC) || g.core.1 == u32::MAX;
    for i in g.base.adts as usize..g.adts.len() {
        let a = *g.adts.at(i);
        if a.np != 0 && (a.der & 127 != 0 || a.derive & 3 != 0) {
            g.generics(a.gt, |sym, q| {
                if sym == a.name {
                    fail(q, format!("type arguments are not allowed on type parameter `{}`", g.name(sym)));
                }
            });
        }
        if a.der & 127 == 0 {
            continue;
        }
        let l: Vec<Ty> = (0..a.np).map(|i| t::PARAM0 + i).collect();
        let ty = if a.np == 0 { a.ty } else { g.intern_app(i as u32, &l) };
        for (k, &(_, lang)) in DERIVES.iter().enumerate() {
            if a.der >> k & 1 == 0 {
                continue;
            }
            let tr = g.lang[lang as usize];
            let x = g.traits[tr as usize];
            let args = if x.np == 1 { ty } else { g.intern_tuple(&[ty, ty]) };
            let mut skip = vec![];
            if a.gt & GC != 0 {
                g.generics(a.gt, |_, q| skip.push(g.tok(q - 1) == lex::kw(lex::s::CONST)));
            }
            let mut b: Vec<Bound> = l
                .iter()
                .enumerate()
                .filter(|x| skip.get(x.0) != Some(&true))
                .map(|x| x.1)
                .map(|t| Bound { tr, args: if x.np == 1 { *t } else { g.intern_tuple(&[*t, *t]) } })
                .collect();
            for (i, _) in skip.iter().enumerate().filter(|x| *x.1) {
                b.extend([COPY, CLONE].map(|tr| Bound { tr, args: l[i] }));
            }
            // It works on copies of the fields.
            if a.repr & attr::PACKED != 0 {
                b.extend(
                    l.iter()
                        .enumerate()
                        .filter(|x| skip.get(x.0) != Some(&true))
                        .map(|x| Bound { tr: COPY, args: *x.1 }),
                );
            }
            // The value has no fields.
            if lang == La::DEFAULT && a.kind == 3 {
                b.clear();
            }
            let hash = lang == La::HASH;
            let nb = b.len();
            if hash {
                b.push(Bound { tr: hasher, args: t::PARAM0 + a.np });
            }
            let b0 = if b.is_empty() { 0 } else { g.bounds.extend(&b) };
            let id = g.timpls.len() as u32;
            let mut items = vec![0; (x.nf + x.nc + x.nt) as usize];
            // Those of the real `Eq` have bodies.
            if x.nf != 0 && g.fns[x.f0 as usize].body == 0 {
                let r = ty | REF << 24;
                let lt = |l: La| g.adts[g.lang[l as usize] as usize].ty;
                let (ps, ret) = match lang {
                    La::DEFAULT => (vec![], ty),
                    La::HASH => (vec![r, (t::PARAM0 + a.np) | MUTREF << 24], t::UNIT),
                    La::DEBUG => (
                        vec![r, lt(La::FORMATTER) | MUTREF << 24],
                        g.intern_app(g.lang[La::RESULT as usize], &[t::UNIT, lt(La::FMT_ERROR)]),
                    ),
                    _ => (
                        vec![r, r],
                        if lang == La::EQ {
                            t::BOOL
                        } else {
                            let o = g.adts[g.lang[La::ORDERING as usize] as usize].ty;
                            if lang == La::ORD {
                                o
                            } else {
                                g.intern_app(g.lang[La::OPTION as usize], &[o])
                            }
                        },
                    ),
                };
                let f = Func {
                    name: g.fns[x.f0 as usize].name,
                    module: a.module,
                    self_ty: ty,
                    sig: a.tok,
                    body: a.tok,
                    params: g.tylist.extend(&ps),
                    nparams: ps.len() as u32,
                    ret,
                    import: 1,
                    igt: a.gt,
                    gt: 0,
                    tr: IMPLF | id,
                    b0,
                    nb: b.len() as u16,
                    nig: a.np as u16,
                    nib: 0,
                    np: (a.np + hash as u32) as u16,
                    has_self: !ps.is_empty(),
                    sized: false,
                    cabi: false,
                    win: false,
                    track: false,
                    vari: false,
                    asyn: false,
                    unsaf: false,
                    feat: false,
                    inner: false,
                    konst: dconst,
                    anon: false,
                    opaques: 0,
                    imp: 0,
                    forever: false,
                    still: false,
                    gives: false,
                    intr: 0,
                    inl: 0,
                    vis: 0,
                };
                items[0] = mkdef(d::FN, g.fns.push(f));
            }
            let head = HEAD | g.head(ty);
            g.timpls.push(TImpl {
                tr,
                args,
                np: a.np,
                b0,
                nb: nb as u32,
                items: g.iitems.extend(&items),
                next: 0,
                tok: a.tok,
                neg: false,
                part: false,
                konst: dconst,
                rlx: (0..a.np.min(64)).filter(|j| fx::relaxed(g, i as u32, *j)).map(|j| 1 << j).sum(),
                dfl: false,
                par: 0,
            });
            g.list_impl(tr, head, id);
        }
    }
}
/// Calls `f` for the projections of parameters in `t`.
fn projs(g: &G, t: Ty, f: &mut dyn FnMut(Ty)) {
    match g.tys[(t & BASE) as usize] {
        Tk::Proj(_, e) => {
            if g.hasp(t) {
                f(t & BASE);
            }
            projs(g, e, f)
        }
        Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) => projs(g, e, f),
        Tk::Tuple(a, n) | Tk::App(_, a, n) => {
            for e in g.tylist.slice(a as usize, n as usize) {
                projs(g, *e, f);
            }
        }
        _ => {}
    }
}
/// A derived impl has the bounds of its struct or enum too, and one for each projection in the type of a field.
fn derived_bounds(g: &'static G, from: usize) {
    for i in from..g.timpls.len() {
        let im = g.timpls[i];
        if im.np == 0 {
            continue;
        }
        let np = g.traits[im.tr as usize].np;
        let a = g.adt(g.trargs(im.tr, &im.args)[0]).unwrap();
        let mut b = g.bounds.slice(im.b0 as usize, im.nb as usize).to_vec();
        b.extend(g.bounds.slice(a.b0 as usize, a.nb as usize));
        // The value that is the default has no fields.
        let nf = if a.kind == 3 && im.tr == g.lang[La::DEFAULT as usize] {
            0
        } else {
            a.nf
        };
        for (k, f) in g.fields.slice(a.f0 as usize, nf as usize).iter().enumerate() {
            let mut told = None;
            projs(g, f.ty, &mut |t| {
                if !*told.get_or_insert_with(|| attr::names_types_of(g, a, k as u32)) {
                    return;
                }
                let x = Bound { tr: im.tr, args: if np == 1 { t } else { g.intern_tuple(&[t, t]) } };
                if !b.iter().any(|y| (y.tr, y.args) == (x.tr, x.args)) {
                    b.push(x);
                }
            });
        }
        if b.len() == im.nb as usize {
            continue;
        }
        let nb = b.len() as u32;
        // Those of the fn come after them.
        let f = (g.traits[im.tr as usize].nf != 0 && g.iitems[im.items as usize] != 0)
            .then(|| g.fns.at(di(g.iitems[im.items as usize]) as usize));
        if let Some(f) = &f {
            b.extend(g.bounds.slice((f.b0 + im.nb) as usize, f.nb as usize - im.nb as usize));
        }
        let b0 = g.bounds.extend(&b);
        let x = g.timpls.at(i);
        (x.b0, x.nb) = (b0, nb);
        if let Some(f) = f {
            (f.b0, f.nb) = (b0, b.len() as u16);
        }
    }
}
/// Is `name` in a `derive_const` of `a`?
#[cold]
fn derived_const(g: &G, a: &glob::Adt, name: &str) -> bool {
    use lex::k;
    let mut q = a.tok - 1;
    while q > 1 && !matches!(g.tok(q) & 63, k::RC | k::SEMI | k::EOF) {
        q -= 1;
        if g.tok(q) == lex::tok(k::IDENT, lex::s::DERIVE_CONST) {
            return (q + 2..q + 1 + (g.tok(q + 1) >> 6))
                .any(|i| g.tok(i) & 63 == k::IDENT && g.name(g.tok(i) >> 6) == name);
        }
    }
    false
}
/// What is derived must hold for every field.
fn derived_fields(g: &'static G, fx: &mut fx::Fx, from: usize) {
    for i in from..g.timpls.len() {
        let im = g.timpls[i];
        let (ty, np) = (g.trargs(im.tr, &im.args)[0], g.traits[im.tr as usize].np);
        let a = g.adt(ty).unwrap();
        if a.kind == 3 && im.tr == g.lang[La::DEFAULT as usize] {
            continue;
        }
        let l = if let Tk::App(_, s, n) = g.tys[ty as usize] {
            g.tylist.slice(s as usize, n as usize)
        } else {
            &[]
        };
        fx.enter_wf(im.b0, im.nb, None, im.tok);
        // Traits that it stands on may be written by hand, with other bounds.
        let bit = DERIVES.iter().position(|d| g.lang[d.1 as usize] == im.tr).unwrap();
        for k in [&[][..], &[0], &[0], &[1, 2], &[], &[], &[]][bit] {
            if a.der >> k & 1 != 0 {
                continue;
            }
            let up = g.lang[DERIVES[*k].1 as usize];
            fx.demand(
                up,
                if g.traits[up as usize].np == 1 {
                    ty
                } else {
                    g.intern_tuple(&[ty, ty])
                },
                attr::name_at(g, a),
            );
        }
        let konst = g.feat(mac::DERIVEC) && !g.in_lib(*g.root) && derived_const(g, a, DERIVES[bit].0);
        attr::each_field(g, a, false, |f| {
            let t = fx.nz(g.subst(f.ty, l));
            if konst
                && g.adt(t).is_some()
                && g.select(im.tr, if np == 1 { t } else { g.intern_tuple(&[t, t]) }, 0)
                    .is_some_and(|x| x.im as usize <= g.timpls.len() && !g.timpls[x.im as usize - 1].konst)
            {
                fail(
                    a.tok - 1,
                    format!(
                        "cannot call the non-const `{}` of `{}` in constant functions",
                        DERIVES[bit].0,
                        g.tyname(t)
                    ),
                );
            }
            fx.demand(im.tr, if np == 1 { t } else { g.intern_tuple(&[t, t]) }, a.tok - 1);
            if a.repr & attr::PACKED != 0 && im.tr != g.lang[La::DEFAULT as usize] {
                fx.demand(COPY, t, a.tok - 1);
            }
        });
    }
}
static DUMP: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("DUMP").is_some());
/// Generates code for every requested instance, including those requested while doing so. `next`: the first one that is
/// not done yet. The threads give up once there is work for more of them, if `more` says that there may be; returns
/// whether they did.
fn instances<C: Gen>(
    g: &'static G,
    cgs: &Mutex<Vec<(usize, C)>>,
    out: &VArr<link::Batch>,
    next: &AtomicUsize,
    more: bool,
    errs: &Mutex<Vec<CompileError>>,
) -> bool {
    let (first, next, busy) = (next, Alone(AtomicUsize::new(next.load(Relaxed))), Alone(AtomicUsize::new(0)));
    let (next, busy) = (&next.0, &busy.0);
    let done: Mutex<Vec<(usize, C)>> = Mutex::new(vec![]);
    let n = cgs.lock().unwrap().len();
    let (left, since) = (std::sync::atomic::AtomicBool::new(false), Instant::now());
    par(n, |_| {
        let Some((w, mut c)) = cgs.lock().unwrap().pop() else {
            return;
        };
        let mut own = ir::Own::default();
        let mut fx: Option<fx::Fx> = None;
        let mut inl: Option<inline::Inl> = None;
        let lib = g.libopt && g.opt.has(opt::LIB);
        // Only here: this thread may read bodies again, in another go.
        let old = show(true);
        loop {
            // Announce work before looking for it: idle workers may leave only once nobody can add more.
            if g.halt.load(Relaxed) || left.load(Relaxed) {
                break;
            }
            busy.fetch_add(1, SeqCst);
            let i = next.load(SeqCst);
            let len = g.insts.len();
            if more && (len > i + 64 || len > i + 8 && since.elapsed().as_micros() > 500) {
                left.store(true, Relaxed);
                break;
            }
            if i < len {
                // Several at a time while there are plenty: most instances are tiny.
                let k = ((len - i) / (2 * n)).clamp(1, 32);
                if next.compare_exchange(i, i + k, SeqCst, SeqCst).is_ok() {
                    for i in i..i + k {
                        let ins = g.inst_at(i);
                        g.whose(i as u32);
                        if g.lines {
                            c.apart();
                        }
                        c.begin();
                        let mut r = link::Batch {
                            worker: (w + g.old.parts.len()) as u32,
                            start: c.code().n as u32,
                            r0: c.relocs().len() as u32,
                            u0: c.unw().frs.len() as u32,
                            p0: c.sites().count(),
                            ..Default::default()
                        };
                        let e = guard(|| {
                            if ins.f < NBF {
                                c.depth(ins.depth);
                                return if (FSIZE..FRT).contains(&ins.f) {
                                    let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
                                    let l = g.tuple_of(ins.args);
                                    let t = l[0];
                                    if ins.f == FCORO {
                                        fx.drop_coro(t);
                                    } else if ins.f > FCORO {
                                        fx.lent_shim(ins.f, t);
                                    } else if ins.f == FSPREAD {
                                        fx.spread(l);
                                    } else if ins.f >= FSHIM {
                                        fx.shim(ins.f == FONCE, l);
                                    } else {
                                        fx.with_meta(ins.f, t);
                                    }
                                    if *DUMP {
                                        fx.b.ir().dump(g, &format!("builtin {}", ins.f));
                                    }
                                    c.func(g, &fx.b.ir(), false);
                                } else if ins.f >= FRT {
                                    c.routine(g, ins.f - FRT)
                                } else if ins.f == FDROP {
                                    c.glue(g, ins.args)
                                } else if ins.f == FADDR {
                                    c.same(g, ins.args)
                                } else if ins.f == FMOVED {
                                    c.moved(g, ins.args)
                                } else {
                                    c.clone_glue(g, ins.args)
                                };
                            }
                            // Bodies of the library always have all optimisations, those in the image and those that
                            // the program makes the code of.
                            let whose = |f: u32| {
                                if f & CLOF != 0 {
                                    g.clos[(f & !CLOF) as usize].own
                                } else {
                                    f
                                }
                            };
                            // Bodies of the library in the image always have all optimisations.
                            let all = g.opt.has(opt::INLINE) || g.of_image(i as u32);
                            let better = all
                                || lib && {
                                    let f = whose(ins.f);
                                    f != NOWN && g.in_lib(g.fns[f as usize].module)
                                };
                            let better = better && {
                                let x = inl.get_or_insert_with(|| inline::Inl::new(g));
                                x.few = !all;
                                all || x.gains(ins.f)
                            };
                            let mut inl = inl.as_mut().filter(|_| better);
                            if let Some(x) = &mut inl {
                                x.inst = i as u32;
                            }
                            let depends = |lib: u8| {
                                if g.old.making {
                                    if lib & pre::DEPENDS != 0 {
                                        g.note_inst(i as u32, pre::CHECKS);
                                    }
                                    if lib & pre::ASKS != 0 {
                                        g.note_inst(i as u32, pre::LAX);
                                    }
                                }
                            };
                            if let Some(k) = inl.as_mut().and_then(|x| x.alone(ins.f, ins.args)) {
                                c.depth(ins.depth);
                                depends(k.lib);
                                if g.old.making {
                                    let n = if inline::Inl::is_big(k) && k.lib & pre::DEPENDS == 0 {
                                        pre::BIG
                                    } else {
                                        0
                                    } | if inl.as_ref().is_some_and(|x| x.is_own(ins.f, k)) {
                                        pre::OWN
                                    } else {
                                        0
                                    };
                                    if n != 0 {
                                        g.note_inst(i as u32, n);
                                    }
                                }
                                if *DUMP {
                                    k.dump(
                                        g,
                                        &format!(
                                            "finished {}",
                                            if ins.f & CLOF != 0 {
                                                "closure"
                                            } else {
                                                g.name(g.fns[ins.f as usize].name)
                                            }
                                        ),
                                    );
                                }
                                c.func(g, k, false);
                                return;
                            }
                            // A fn pointer to a method of an object: it may have no body.
                            let virt = ins.f & CLOF == 0
                                && g.fns[ins.f as usize].of_trait().is_some()
                                && g.fn_virt(ins.f, ins.args);
                            let b = if virt {
                                wide_body(g, ins.f, None, fx.get_or_insert_with(|| fx::Fx::new(g)))
                            } else if ins.f & CLOF != 0 {
                                g.clo_ir(ins.f & !CLOF, &mut fx)
                            } else if ins.f >= g.base.fns && ins.f < *g.dfn0 {
                                g.gbodies.raw_get(ins.f)
                            } else {
                                let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
                                // Also one without parameters: read a second time for the pass, its closures and
                                // constants would be there twice.
                                dep_body(g, ins.f, fx)
                            };
                            let b0 = b;
                            let fun = if ins.f & CLOF == 0 {
                                ins.f
                            } else {
                                g.clos[(ins.f & !CLOF) as usize].own
                            };
                            let b = if virt {
                                b
                            } else if fun != NOWN
                                && ins.args != t::UNIT
                                && (g.tuple_of(ins.args).iter().any(|t| g.no_size(*t))
                                    || is_open(g, unsafe { &*b }, ins.args))
                            {
                                let w = wide_body(g, fun, Some(ins.args), fx.get_or_insert_with(|| fx::Fx::new(g)));
                                let by = unsafe { (*w).open };
                                if !by.is_empty() {
                                    let l = g.tuple_of(ins.args);
                                    if by.iter().any(|t| !g.no_size(g.subst(*t, l))) {
                                        fail(
                                            0,
                                            "unsupported: a value that has a size, passed on where another has none",
                                        );
                                    }
                                }
                                if ins.f & CLOF == 0 {
                                    w
                                } else {
                                    let x = g.clos[(ins.f & !CLOF) as usize];
                                    let (y, kept) = g.wide_clo(fun, x.nth, &mut fx);
                                    let (yc, y) = (y, g.clos[y as usize]);
                                    // Callers know the first closure: the second must have the same captures.
                                    let caps = |c: &Clo| {
                                        let l = g.tuple_of(ins.args);
                                        g.tylist
                                            .slice(c.caps as usize, c.ncaps as usize)
                                            .iter()
                                            .map(|t| {
                                                let l = g.layout(g.subst(*t, l));
                                                (l.size, l.lg)
                                            })
                                            .collect::<Vec<_>>()
                                    };
                                    // Fields that share their room, too.
                                    let whole = |c: u32| {
                                        let t = g.intern(Tk::Closure(c, ins.args));
                                        let l = g.layout(t);
                                        (
                                            l.size,
                                            l.lg,
                                            (0..g.clos[c as usize].ncaps)
                                                .map(|i| g.field_off(t, i))
                                                .collect::<Vec<_>>(),
                                        )
                                    };
                                    if x.kind != y.kind
                                        || caps(&x) != caps(&y)
                                        || x.at != y.at && whole(ins.f & !CLOF) != whole(yc)
                                    {
                                        fail(x.tok, "unsupported: this closure with a type that has no size");
                                    }
                                    kept
                                }
                            } else {
                                b
                            };
                            // `()`: a fn of another crate without parameters, see `plain_fn`.
                            let args = if ins.args == t::UNIT {
                                g.intern_tuple(&[])
                            } else {
                                ins.args
                            };
                            // The same body with its small callees in it. It is for the pass only.
                            let raw = unsafe { &*b };
                            let mut tried = false;
                            let b = raw.instance(g, args, &mut own);
                            if b.deadb {
                                b.required(g);
                                if ins.f & CLOF == 0 && args != t::UNIT {
                                    mention::endless(g, raw, &b, ins.f);
                                }
                            }
                            depends(b.lib);
                            c.depth(ins.depth);
                            if *DUMP {
                                b.dump(
                                    g,
                                    &format!(
                                        "instance {}",
                                        if ins.f & CLOF != 0 {
                                            "closure"
                                        } else {
                                            g.name(g.fns[ins.f as usize].name)
                                        }
                                    ),
                                );
                            }
                            if let Some(x) = inl.as_mut().filter(|_| std::ptr::eq(raw, b0)) {
                                if !inline::busy(g, &b) {
                                    if let Some(k) = x.flat(ins.f, raw, false).filter(|k| !is_open(g, k, args)) {
                                        let mut own = ir::Own::default();
                                        tried = true;
                                        if let Some(b) = x.top(ins.f, &k.instance(g, args, &mut own)) {
                                            depends(b.lib);
                                            if *DUMP {
                                                b.dump(g, "better");
                                            }
                                            c.func(g, &b, false);
                                            return;
                                        }
                                    }
                                }
                            }
                            let better = inl.as_mut().filter(|_| !tried).and_then(|x| x.top(ins.f, &b));
                            if let Some(k) = &better {
                                depends(k.lib);
                                if *DUMP {
                                    k.dump(g, "better");
                                }
                            }
                            c.func(g, better.as_ref().unwrap_or(&b), ins.f == *g.main);
                        });
                        let e = match e {
                            Err(e)
                                if ceval::ran()
                                    && !g.old.making
                                    && *g.main != u32::MAX
                                    && ins.f >= NBF
                                    && stub(g, ins, &mut c, &mut r) =>
                            {
                                let mut e = e;
                                g.blame(&mut e);
                                g.unsure.lock().unwrap().push((glob::RINST | i as u32, e));
                                inl = None;
                                fx = None;
                                Ok(())
                            }
                            e => e,
                        };
                        if let Err(mut e) = e {
                            r.f1 = u32::MAX;
                            fx = None;
                            if e.tok == 0 {
                                e.tok = g.ftok(ins.f);
                            }
                            g.blame(&mut e);
                            errs.lock().unwrap().push(e);
                        }
                        (r.end, r.r1, r.u1, r.p1, r.fit) = (
                            c.code().n as u32,
                            c.relocs().len() as u32,
                            c.unw().frs.len() as u32,
                            c.sites().count(),
                            c.need(),
                        );
                        out.set(i, r);
                    }
                }
                busy.fetch_sub(1, SeqCst);
                continue;
            }
            if busy.fetch_sub(1, SeqCst) == 1 && next.load(SeqCst) >= g.insts.len() {
                break;
            }
            if !errs.lock().unwrap().is_empty() {
                break;
            }
            std::thread::yield_now();
        }
        show(old);
        pre::loud();
        done.lock().unwrap().push((w, c));
    });
    first.store(next.load(Relaxed), Relaxed);
    cgs.lock().unwrap().extend(done.into_inner().unwrap());
    left.into_inner()
}
/// Code for an instance that cannot be made, which only panics: it is linked if nothing ever calls it. False if there
/// is no body to go by.
#[cold]
fn stub<C: Gen>(g: &'static G, ins: Instance, c: &mut C, r: &mut link::Batch) -> bool {
    let b = if ins.f & CLOF != 0 {
        g.clos[(ins.f & !CLOF) as usize].kept
    } else {
        g.gbodies.raw_get(ins.f)
    };
    if (b as usize) < 3 || ins.args != t::UNIT && g.tuple_of(ins.args).iter().any(|t| g.no_size(*t)) {
        return false;
    }
    guard(|| {
        (r.start, r.r0, r.u0, r.p0) =
            (c.code().n as u32, c.relocs().len() as u32, c.unw().frs.len() as u32, c.sites().count());
        let mut own = ir::Own::default();
        let b = unsafe { &*b }.instance(
            g,
            if ins.args == t::UNIT {
                g.intern_tuple(&[])
            } else {
                ins.args
            },
            &mut own,
        );
        let trap = [ir::Inst { op: ir::op::TRAP, uses: 0, x: 0, ty: 0, a: 0, b: 0 }];
        c.func(
            g,
            &ir::Ir {
                insts: &trap,
                at: &[],
                notes: &lines::NO_NOTES,
                due: &[],
                nodes: &[],
                bigcross: &[],
                hops: &[],
                ncalls: 0,
                ndrops: 0,
                stop: 0,
                deadb: false,
                ..b
            },
            false,
        );
    })
    .is_ok()
}
/// Is one of the associated types that this first body has thin pointers to, unsized with these arguments?
#[inline]
pub fn is_open(g: &G, b: &ir::Kept, args: Ty) -> bool {
    !b.open.is_empty() && {
        let l = g.tuple_of(args);
        b.open.iter().any(|t| g.no_size(g.subst(*t, l)))
    }
}
/// The IR of generic fn `f` for instances with arguments that have no size, see `Fx::wide`. Without `args`: that of a
/// trait's fn, called through a vtable.
#[cold]
#[inline(never)]
pub fn wide_body<'g>(g: &'g G, f: u32, args: Option<Ty>, fx: &mut fx::Fx<'g>) -> *const ir::Kept {
    // Where a generic body passes on an associated type, the argument is only known now.
    if let Some(args) = args {
        for (i, t) in g.tuple_of(args).iter().enumerate() {
            if g.no_size(*t) && (i > 63 || fx.relaxed_of(f as usize) >> i & 1 == 0) {
                fail(
                    0,
                    format!(
                        "the size for values of type `{}` cannot be known, as a type argument of `{}` needs one",
                        g.tyname(*t),
                        g.name(g.fns[f as usize].name)
                    ),
                );
            }
        }
    }
    wide_ir(g, f, args.is_none(), fx)
}
/// The same, when the arguments need no look.
pub fn wide_ir<'g>(g: &'g G, f: u32, thunk: bool, fx: &mut fx::Fx<'g>) -> *const ir::Kept {
    let slot = g
        .wbodies
        .lock()
        .unwrap()
        .entry(if thunk { f | 1 << 31 } else { f })
        .or_default()
        .clone();
    *slot.get_or_init(|| {
        if !thunk {
            if let Some(k) = g.old_ir(pre::WIDEIR, f) {
                return k as usize;
            }
        }
        (fx.wide, fx.thunk) = (true, thunk);
        let k = guard(|| {
            image::within(g, g.fns[f as usize].module, || {
                fx.func(f as usize);
                fx.b.keep(g)
            })
        });
        (fx.wide, fx.thunk) = (false, false);
        match k {
            Ok(k) => k as usize,
            Err(e) => std::panic::resume_unwind(Box::new(e)),
        }
    }) as *const ir::Kept
}
/// What a crate of macros may have in it, and the signatures of its macros.
#[cold]
fn macro_crate(g: &'static G, fx: &mut fx::Fx) {
    use lex::{k, kw, s};
    let is_pub = |p: u32| g.tok(p) == kw(s::PUB) && g.tok(p + 1) & 63 != k::LP;
    let macs = g.mac_fns();
    if !*g.testing {
        let fns = g
            .fns
            .slice(g.base.fns as usize, g.fns.len() - g.base.fns as usize)
            .iter()
            .enumerate();
        let fns = fns
            .filter(|(i, f)| {
                f.module == *g.root
                    && f.self_ty == NONE
                    && f.tr == 0
                    && f.import == 0
                    && f.body != 0
                    && is_pub(quals(g, f.sig) - 1)
                    && !macs.iter().any(|m| m.f == g.base.fns + *i as u32)
            })
            .map(|(_, f)| f.sig - 1);
        let adts = g
            .adts
            .slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize)
            .iter()
            .filter(|a| a.module == *g.root && a.vis == 0)
            .map(|a| a.tok);
        let uses = (0..g.imports.len())
            .map(|i| &g.imports[i])
            .filter(|i| i.module == *g.root && i.vis == 0 && i.flags & glob::XCRATE == 0)
            .map(|i| i.tok);
        if let Some(p) = fns.chain(adts).chain(uses).min() {
            fail(
                p,
                "`proc-macro` crate types currently cannot export any items other than functions tagged with \
                `#[proc_macro]`, `#[proc_macro_derive]`, or `#[proc_macro_attribute]`",
            );
        }
    }
    let exported = (g.base.macs as usize..g.mac.list.len())
        .map(|i| g.mac_of(i))
        .filter(|m| m.exported && g.own(m.open) && g.tok(m.open - 2) != kw(s::MACRO));
    if let Some(p) = exported.map(|m| m.open - 3).min() {
        fail(p, "cannot export macro_rules! macros from a `proc-macro` crate type currently");
    }
    let ts = g.token_stream();
    for m in &macs {
        let (mf, n) =
            (g.fns[m.f as usize], ["", "proc_macro", "proc_macro_attribute", "proc_macro_derive"][m.kind as usize]);
        if mf.module != *g.root || mf.self_ty != NONE || mf.tr != 0 {
            fail(mf.sig, format!("functions tagged with `#[{n}]` must currently reside in the root of the crate"));
        }
        if !is_pub(quals(g, mf.sig) - 1) {
            fail(mf.sig, format!("functions tagged with `#[{n}]` must be `pub`"));
        }
        if m.kind == 2 && matches!(&m.name[..], "cfg" | "cfg_attr") {
            fail(mf.sig, format!("name `{}` is reserved in attribute namespace", m.name));
        }
        // Its own parameters may stand for a `TokenStream`.
        let l = g.tylist.slice(mf.params as usize, mf.nparams as usize);
        let fits = l.iter().chain([&mf.ret]).all(|t| {
            let t = fx.nz(*t);
            t == ts || matches!(g.tys[t as usize], Tk::Param(..))
        });
        if mf.unsaf || mf.cabi || mf.asyn || l.len() != 1 + (m.kind == 2) as usize || !fits {
            fail(
                mf.sig,
                format!(
                    "{} macro has incorrect signature",
                    ["", "function-like proc", "attribute proc", "derive proc"][m.kind as usize]
                ),
            );
        }
    }
    for (i, m) in macs.iter().enumerate() {
        // Where it says its name.
        let mine = if m.kind == 3 {
            m.at + 2
        } else {
            g.fns[m.f as usize].sig - 1
        };
        let other = g.names.get(*g.root, mac::MACSYM | g.tok(mine) >> 6).ty;
        let at = if macs[..i].iter().any(|x| x.name == m.name) {
            mine
        } else if dk(other) == d::MACRO && g.own(g.mac_of(di(other)).open) {
            g.mac_of(di(other)).open.max(mine)
        } else {
            continue;
        };
        fail(at, format!("the name `{}` is defined multiple times", m.name));
    }
}
/// Where `const unsafe extern "C" fn` begins of the fn whose parameters are at `q`.
fn quals(g: &G, mut q: u32) -> u32 {
    use lex::{kw, s};
    while g.tok(q) != kw(s::FN) {
        q -= 1;
    }
    while g.tok(q - 1) & 63 == lex::k::STR
        || [s::UNSAFE, s::EXTERN, s::CONST, s::ASYNC]
            .iter()
            .any(|k| g.tok(q - 1) == kw(*k))
    {
        q -= 1;
    }
    q
}
/// The IR of generic fn `f` of another crate, which is made by whoever asks first. The others wait: that depends on no
/// other body.
pub fn dep_body<'g>(g: &'g G, f: u32, fx: &mut fx::Fx<'g>) -> *const ir::Kept {
    let slot = unsafe { AtomicUsize::from_ptr(g.gbodies.spot(f as usize) as *mut usize) };
    loop {
        match slot.load(Acquire) {
            0 => {
                if let Some(k) = g.old_ir(pre::FNIR, f) {
                    slot.store(k as usize, Release);
                    return k;
                } else if slot.compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
                    match guard(|| {
                        image::within(g, g.fns[f as usize].module, || {
                            fx.func(f as usize);
                            fx.publish();
                            fx.b.keep(g)
                        })
                    }) {
                        Ok(k) => {
                            slot.store(k as usize, Release);
                            return k;
                        }
                        Err(e) => {
                            slot.store(2, Release);
                            std::panic::resume_unwind(Box::new(e));
                        }
                    }
                }
            }
            1 => std::thread::yield_now(),
            2 => fail(0, "error in a dependency"),
            p => return p as *const ir::Kept,
        }
    }
}
impl G {
    /// The `n`-th closure of generic fn `f` as its body for arguments without a size has it, which was asked for
    /// before, and its IR. Both may be of an image.
    #[cold]
    #[inline(never)]
    fn wide_clo(&self, f: u32, n: u32, fx: &mut Option<fx::Fx<'static>>) -> (u32, *const ir::Kept) {
        let g: &'static G = unsafe { &*(self as *const G) };
        let now = || g.wclos.lock().unwrap().get(&(f, n)).copied();
        if let Some(c) = now().or_else(|| g.made([pre::WCLO, f, n, 0])) {
            let k = g.clos[c as usize].kept;
            if !k.is_null() {
                return (c, k);
            }
            if let Some(k) = g.old_ir(pre::CLOIR, c) {
                return (c, k);
            }
        }
        // That of the image is not right for this program.
        let slot = g.wbodies.lock().unwrap().entry(f | 3 << 30).or_default().clone();
        slot.get_or_init(|| {
            let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
            fx.wide = true;
            let k = guard(|| {
                image::within(g, g.fns[f as usize].module, || {
                    fx.func(f as usize);
                    fx.b.keep(g)
                })
            });
            fx.wide = false;
            match k {
                Ok(k) => k as usize,
                Err(e) => std::panic::resume_unwind(Box::new(e)),
            }
        });
        let c = now().unwrap();
        (c, g.clos[c as usize].kept)
    }
    /// The IR of closure `c`. If it is from an image, the body it is in has to be read here first.
    pub fn clo_ir(&self, c: u32, fx: &mut Option<fx::Fx<'static>>) -> *const ir::Kept {
        let x = &self.clos[c as usize];
        if c >= self.base.clos || !x.kept.is_null() {
            return x.kept;
        }
        if let Some(k) = self.old_ir(pre::CLOIR, c) {
            return k;
        }
        let g: &'static G = unsafe { &*(self as *const G) };
        if x.own == NOWN && x.nth != NONE {
            ceval::closure(self, x.nth as usize, c as usize);
            return self.clos[c as usize].kept;
        }
        if x.own == NOWN {
            fail(x.tok, "internal compiler error: a closure of a constant of the library is not in its image");
        }
        let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
        dep_body(g, x.own, fx);
        // The body may have been there without being read.
        if self.clos[c as usize].kept.is_null() {
            let slot = g.wbodies.lock().unwrap().entry(x.own | 1 << 30).or_default().clone();
            slot.get_or_init(|| {
                match guard(|| {
                    image::within(g, g.fns[x.own as usize].module, || {
                        fx.func(x.own as usize);
                        fx.b.keep(g)
                    })
                }) {
                    Ok(k) => k as usize,
                    Err(e) => std::panic::resume_unwind(Box::new(e)),
                }
            });
        }
        self.clos[c as usize].kept
    }
}
/// Has fn `f` of another crate checked, for its opaque types. `G::seen`: not if a fn of this crate has an `impl Trait`
/// as its result for a trait of another one, whose code then may call it.
fn seen(g: &G) -> bool {
    g.atys.len() <= g.base.atys as usize
        || !(g.base.fns as usize..g.fns.len()).any(|f| {
            let x = &g.fns[f];
            x.opaques != 0 && x.tr & IMPLF != 0 && g.timpls[(x.tr & !IMPLF) as usize].tr < g.base.traits
        })
}
pub fn ask_body(g: &G, f: u32) {
    let g: &'static G = unsafe { &*(g as *const G) };
    fx::with_kept(g, true, |fx| {
        dep_body(g, f, fx);
    });
}

/// Reads the body of `f` of this crate, which defines opaque types, unless that was done; what waits for these types
/// waits for it. Compiled is it last.
fn own_body(g: &'static G, f: u32, fx: &mut fx::Fx) -> Result<(), CompileError> {
    let me = std::thread::current().id();
    loop {
        let mut l = g.reading.lock().unwrap();
        let mut at = match l.0.get(&f) {
            None => {
                l.0.insert(f, Some(me));
                l.1.remove(&me);
                break;
            }
            Some(None) => {
                l.1.remove(&me);
                return Ok(());
            }
            Some(Some(t)) => *t,
        };
        // Who reads it may wait for somebody, too: for this one in the end?
        for _ in 0..1000 {
            if at == me {
                l.1.remove(&me);
                drop(l);
                return guard(|| fail(g.fns[f as usize].sig, fx::opaque::LATER));
            }
            let Some(Some(Some(t))) = l.1.get(&at).map(|f| l.0.get(f)) else {
                break;
            };
            at = *t;
        }
        l.1.insert(me, f);
        drop(l);
        std::thread::yield_now();
    }
    let r = guard(|| {
        fx.func(f as usize);
        fx.publish();
        g.gbodies.set(f as usize, fx.b.keep(g));
        if g.fns[f as usize].np == 0 {
            g.lates.lock().unwrap().push(f);
        }
    });
    {
        let mut l = g.reading.lock().unwrap();
        if r.is_ok() {
            l.0.insert(f, None);
        } else {
            l.0.remove(&f);
        }
    }
    r.map_err(|mut e| {
        if e.tok == 0 {
            e.tok = fx.lost(f as u32);
        }
        e
    })
}
/// Sees to it that `AType::hid` is there for opaque type `it` of this crate, for a constant or the size of a type.
#[cold]
pub fn ask_own(g: &G, it: u32) {
    let g: &'static G = unsafe { &*(g as *const G) };
    let x = g.atys[it as usize];
    // Of another crate: only what a constant defines, the fns are asked in `reveal`.
    if x.hid != 0 || it < g.base.atys && x.tr & !OPAQUE != fx::opaque::NOFN {
        return;
    }
    if !*g.sigs && x.tr & !OPAQUE == fx::opaque::NOFN {
        return;
    }
    let _none = pre::Reading::none();
    let gen = glob::GENERIC.replace(false);
    let f = x.tr & !OPAQUE;
    let r = if f != fx::opaque::NOFN {
        image::within(g, *g.root, || own_body(g, f, &mut fx::Fx::new(g)))
    } else {
        let c = g.kdefs.lock().unwrap().iter().find(|x| x.1 == it).map(|x| x.0);
        guard(|| {
            if let Some(c) = c {
                if g.consts[c as usize].np == 0 {
                    ceval::eval(g, c as usize);
                } else {
                    ceval::build(g, c as usize);
                }
            }
        })
    };
    glob::GENERIC.set(gen);
    if let Err(e) = r {
        std::panic::resume_unwind(Box::new(e));
    }
    if f != fx::opaque::NOFN && g.atys[it as usize].hid == 0 {
        same_opaque(g, it);
    }
}
/// A signature that a constant needs early is read again later, and then has other opaque types: `it` is what the one
/// at the same place is.
#[cold]
fn same_opaque(g: &G, it: u32) {
    let tok = g.atys[it as usize].tok;
    let known = (g.base.atys as usize..g.atys.len())
        .map(|i| &g.atys[i])
        .find(|x| x.tok == tok && x.tr & OPAQUE != 0 && x.hid != 0)
        .map(|x| x.hid);
    if let Some(hid) = known {
        g.atys.at(it as usize).hid = hid;
    }
}
/// There is no `main`: is one declared in an `extern` block?
#[cold]
fn no_main(g: &G) -> &'static str {
    if !g.feat(mac::NOSTD) || g.feat(mac::WITHSTD) {
        return "undefined symbol: `main`";
    }
    if !g
        .exports
        .lock()
        .unwrap()
        .iter()
        .any(|e| e.1 == attr::HANDLER && e.0 >= g.base.fns)
    {
        return "`#[panic_handler]` function required, but not found";
    }
    if g.unwind {
        "unwinding panics are not supported without std"
    } else {
        "undefined symbol: `main`"
    }
}
#[cold]
fn foreign_main(g: &G) {
    for f in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[f];
        if f.name == lex::s::MAIN && f.body == 0 && f.tr == 0 && f.self_ty == NONE && g.own(f.sig) {
            fail(attr::head_of(g, f.sig - 1), "the `main` function cannot be declared in an `extern` block");
        }
    }
}
/// `e` is told at the last token of the first file, or its last character if it has none.
#[cold]
fn at_end_of_root(g: &G, e: &mut CompileError) {
    let Some(first) = g.cut(g.crates.last().map_or(0, |c| c.tok)) else {
        return;
    };
    let last = end_of_root(g);
    if last > first.base && g.tok(last) & 63 != lex::k::EOF {
        return;
    }
    let file = first.file;
    if let Some(i) = g.src[file.s..file.e].iter().rposition(|c| !c.is_ascii_whitespace()) {
        (e.tok, e.at) = (0, Some((file, file.s + i)));
    }
}

/// What is imported as `main`, else the last token of the root file.
#[cold]
fn end_of_root(g: &G) -> u32 {
    let named = (0..g.imports.len())
        .map(|i| &g.imports[i])
        .find(|i| i.module == *g.root && i.name == lex::s::MAIN);
    if let Some(i) = named {
        return i.tok;
    }
    let Some(first) = g.cut(g.crates.last().map_or(0, |c| c.tok)) else {
        return 0;
    };
    let last = g
        .files
        .cuts
        .iter()
        .filter(|c| c.n != 0 && std::ptr::eq(c.file, first.file))
        .last();
    last.map_or(0, |c| c.base + c.n - 1)
}
fn report(g: &G, e: &CompileError) {
    // Of many errors the first decides, and only once.
    static FIRST: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let syntax = *FIRST.get_or_init(|| match mac::syntax::first(g).filter(|s| goes_first(g, e, s)) {
        Some(s) => {
            tell(g, "error", &s);
            true
        }
        None => false,
    });
    if !syntax {
        tell(g, "error", e);
    }
}
/// Is `s`, an error of syntax, told instead of `e`? Not if that is on the same line: it knows more then. Nor if the
/// text cannot be cut into tokens, as with a comment that has no end: rustc does that first.
fn goes_first(g: &G, e: &CompileError, s: &CompileError) -> bool {
    let line = |e: &CompileError| {
        let mut e = CompileError { tok: e.tok, msg: e.msg.clone(), at: e.at };
        g.blame(&mut e);
        match e.at {
            Some((f, o)) => (f.rank.load(Relaxed), g.line(f, o).0),
            None => (g.order(e.tok).0, g.place(e.tok).0),
        }
    };
    if e.tok == 0 {
        return e.at.is_none();
    }
    line(e) != line(s)
}
fn tell(g: &G, level: &str, e: &CompileError) {
    let mut e = CompileError { tok: e.tok, msg: e.msg.clone(), at: e.at };
    g.blame(&mut e);
    // Without a place: that of the crate.
    let tok = g.srcpos(if e.tok == 0 {
        g.crates.last().map_or(0, |c| c.tok)
    } else {
        e.tok
    });
    let (file, (line, col)) = match e.at {
        Some((f, o)) => (f.path, g.line(f, o)),
        None => (g.cut(tok).map_or(&g.path[..], |c| c.file.path), g.place(tok)),
    };
    let msg = if tok != 0 && e.at.is_none() && g.tok(tok) == lex::odd::SUFFIX {
        lex::SUFFIX
    } else {
        &e.msg
    };
    let call = if tok != 0
        && g.place(tok).0 != 0
        && e.at
            .is_some_and(|(f, o)| !std::ptr::eq(f, g.cut(tok).map_or(f, |c| c.file)) || o != g.offset(tok))
    {
        let (l, c) = g.place(tok);
        format!("\n  = in the macro call at {}:{l}:{c}", g.cut(tok).map_or(&g.path[..], |c| c.file.path))
    } else {
        String::new()
    };
    opts::tell(level, msg, &format!("\n --> {file}:{line}:{col}{call}"));
}
/// The types, traits and fns that the compiler knows by number.
fn builtin(g: &G) {
    let (pw, pk) = (g.pw, g.pk);
    g.names.get_mut().reserve(16);
    for _ in 0..t::NPRIM {
        g.tys.push(Tk::Prim);
        g.gp.push(0);
    }
    for (sz, kd) in [
        (0, 0),
        (0, 0),
        (1, 8),
        (4, 10),
        (16, 0),
        (1, 12),
        (2, 13),
        (4, 14),
        (8, 15),
        (pw, pk | 4),
        (1, 8),
        (2, 9),
        (4, 10),
        (8, 11),
        (pw, pk),
        (16, 0),
        (0, 0),
        (4, KF32),
        (8, KF64),
        (2, 9),
        (16, 0),
    ] {
        g.lay
            .push(Layout { size: sz, lg: sz.max(1).trailing_zeros() as u8, kind: kd }.pack());
    }
    for i in 0..t::NPARAM {
        g.tys.push(Tk::Param(i));
        g.gp.push(1);
        g.lay.push(Layout { size: u32::MAX, lg: 0, kind: 0 }.pack());
    }
    g.modules.push(Module::default());
    // `trait Clone { fn clone(&self) -> Self; } trait Copy: Clone {}`
    let own = Trait {
        lang: 0,
        name: lex::s::COPY,
        module: 0,
        gt: 0,
        lt: 0,
        tok: 0,
        np: 1,
        f0: 0,
        nf: 0,
        c0: 0,
        nc: 0,
        t0: 0,
        nt: 0,
        b0: g.bounds.push(Bound { tr: CLONE, args: t::PARAM0 }),
        ns: 1,
        na: 1,
        nb: 1,
        state: 2,
        sized: true,
        auto: false,
        uns: false,
        konst: true,
        spec: 0,
    };
    g.traits.push(own);
    g.traits.push(Trait { name: lex::s::CLONE, nf: 1, ns: 0, nb: 0, ..own });
    // `trait FnOnce<A> { type Output; } trait FnMut<A>: FnOnce<A> {} trait Fn<A>: FnMut<A> {}`
    let fa = g.intern_tuple(&[t::PARAM0, t::PARAM0 + 1]);
    g.traits.push(Trait { name: lex::s::FNONCE, np: 2, nt: 1, ns: 0, nb: 0, ..own });
    for (name, up) in [(lex::s::FNMUT, FNONCE), (lex::s::TFN, FNMUT)] {
        g.traits
            .push(Trait { name, np: 2, b0: g.bounds.push(Bound { tr: up, args: fa }), ..own });
    }
    // `trait Drop { fn drop(&mut self); }`
    g.traits
        .push(Trait { name: lex::s::TDROP, f0: FDROP, nf: 1, ns: 0, nb: 0, ..own });
    let x = mkdef(
        d::ATYPE,
        g.atys.push(AType {
            name: lex::s::OUTPUT,
            tr: FNONCE,
            tok: 0,
            b0: 0,
            nb: 0,
            hid: 0,
            gt: 0,
            np: 0,
            w0: 0,
            nw: 0,
            rlx: false,
            sized: false,
            al: 0,
        }),
    );
    g.names.set(TROWN | FNONCE, lex::s::OUTPUT, 0, x);
    let x = mkdef(
        d::FN,
        g.fns.push(Func {
            name: lex::s::FCLONE,
            module: 0,
            self_ty: t::PARAM0,
            sig: 0,
            body: 0,
            params: g.tylist.push(t::PARAM0 | REF << 24),
            nparams: 1,
            ret: t::PARAM0,
            import: 0,
            igt: 0,
            gt: 0,
            tr: CLONE + 1,
            b0: 0,
            nb: 0,
            nig: 1,
            nib: 0,
            np: 1,
            has_self: true,
            sized: true,
            cabi: false,
            win: false,
            vari: false,
            asyn: false,
            unsaf: false,
            feat: false,
            inner: false,
            konst: false,
            track: false,
            anon: false,
            opaques: 0,
            imp: 0,
            forever: false,
            still: false,
            gives: false,
            intr: 0,
            inl: 0,
            vis: 0,
        }),
    );
    g.names.set(TROWN | CLONE, lex::s::FCLONE, 1, x);
    for _ in FCALL..FDROP {
        g.fns
            .push(Func { name: 0, tr: FN + 1, nparams: 0, np: 1, sized: false, ..g.fns[FCLONE as usize] });
    }
    g.fns.push(Func {
        name: lex::s::FDROP,
        tr: DROP + 1,
        params: g.tylist.push(t::PARAM0 | MUTREF << 24),
        ret: t::UNIT,
        ..g.fns[FCLONE as usize]
    });
    g.names.set(TROWN | DROP, lex::s::FDROP, 1, mkdef(d::FN, FDROP));
    for _ in FMOVED..NBF {
        g.fns.push(Func { name: 0, tr: 0, nparams: 0, ..g.fns[FCLONE as usize] });
    }
    g.list_item(lex::s::FCLONE, g.titems.push(TItem { def: x, tr: CLONE, next: 0, n: 0 }));
}
/// What tells a crate from others: all that it is made from. Not in which image, or by how many threads.
fn crate_id(g: &G, c: &Crate, libs: &[(String, u64)], files: &[&load::File]) -> u64 {
    let mut b: Vec<u8> = image::ID.to_le_bytes().to_vec();
    let mut s = |x: &str| {
        b.extend(x.len().to_le_bytes());
        b.extend(x.as_bytes());
    };
    for x in [g.target.name, &c.name, &c.metadata, &c.edition] {
        s(x);
    }
    for x in &c.remap {
        s(&x.0);
        s(&x.1);
    }
    for x in c.cfgs() {
        s(x);
    }
    s(if c.outer { "outer" } else { "" });
    for (n, k) in libs {
        s(n);
        s(&k.to_string());
    }
    s("");
    for (n, id) in &c.externs {
        s(n);
        s(&id.to_string());
    }
    // A set of libraries lies where other projects find it: the macros that it asks must be those of this one.
    for (n, p) in &c.procs {
        s(n);
        s(p);
        s(&std::fs::read(p).map_or(0, |b| image::hash(&b)).to_string());
    }
    for f in files {
        s(&f.path);
        s(&image::hash(&g.src[f.s..f.e]).to_string());
    }
    image::hash(&b)
}
/// `--library`: this crate is a part of the real library (alloc, std, or what they stand on), which may do what others
/// may not.
pub static INSIDE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[inline]
pub fn inside() -> bool {
    INSIDE.load(std::sync::atomic::Ordering::Relaxed)
}
/// May this crate have unstable features? Not with a stable rustc, which we are, unless `RUSTC_BOOTSTRAP` is 1 or names
/// the crate as `--crate-name` does.
pub static UNSTABLE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn compile<C: Gen + 'static>(Job { o, base, externs, procs, given, assets, drops }: Job) -> i32 {
    let (target, input, threads, time, trusted) = (o.target, o.input.as_str(), o.threads, o.time, given.is_some());
    let at = base.as_ref().map_or(image::Free::default(), |b| b.free());
    let t0 = Instant::now();
    let mut marks: Vec<(&str, f64)> = vec![];
    let mut last = t0;
    macro_rules! mark {
        ($n:expr) => {{
            let n = Instant::now();
            marks.push(($n, (n - last).as_secs_f64() * 1e3));
            last = n;
        }};
    }
    // Read.
    let (src, len) = match match &given {
        None => match realstd::patched(input) {
            None => util::map_file(input, at.text, load::MADE + mac::TEXT),
            Some(t) => t.map(|t| util::copied(t, at.text, load::MADE + mac::TEXT)),
        },
        Some(l) => Ok(util::copied(l[input], at.text, load::MADE + mac::TEXT)),
    } {
        Ok(v) => v,
        Err(e) => {
            opts::error(&format!("{input}: {e}"), "");
            return 1;
        }
    };
    if len < util::MUCH {
        util::huge_pages(false);
    }
    let more = threads == 0;
    // With several threads, symbols, types and tokens get their numbers and places by chance. Programs do not show it,
    // but images do; and those that anybody may make again must fit what stands on them. A part of the library: with
    // its code, which is made for the usual options. Nobody has it with others. One that is only there to join others
    // has none: that would be made anew each time, and of all below it.
    let making = !trusted
        && o.lib
        && if base.is_none() {
            o.name == "core"
        } else {
            inside() && realstd::with_code(&o.name)
        }
        && !o.rlib.is_empty()
        && o.loud
        && o.libopt;
    // For the images of the library the tables are to be small and in order, as every program reads them.
    let one = trusted || making || o.repro && o.lib;
    // Several threads make the code of core, alloc and std. That of the others is made in one order, so that they are
    // the same if they are made again.
    let wanted = if making && base.is_some() && !matches!(&o.name[..], "alloc" | "std") {
        1
    } else if making && more {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
    } else if more {
        if len < 32 << 10 {
            1
        } else {
            8.min(1 + len / (32 << 10))
        }
    } else {
        threads
    };
    let mut threads = if one { 1 } else { wanted };
    par::start(wanted); // they can start while the tables are set up
    mark!("read");
    // Typically 0.53 bytes of tokens per byte of source. Several threads leave gaps, and would wait for each other on
    // one huge page. Behind those of the root file is room for other files, the macros of `core` and expansions.
    let (own, room) = (len * 4, (2 * lex::XMAX - len + (load::MADE + mac::TEXT >> 6)) * 4);
    let toks = if threads > 1 {
        reserve(own + room)
    } else {
        reserve_more(at.toks * 4, own, len / 2, room)
    } as *mut u32;
    let nsym = base.as_ref().map_or(0, |b| b.nsym());
    // a token has at least a byte; macros make more than there is in the source
    let cap = at.text + len + nsym + (1 << 24);
    let (pw, pk) = (1u32 << target.lg, 8 | target.lg);
    static GS: AtomicUsize = AtomicUsize::new(1);
    let g = G {
        id: GS.fetch_add(1, Relaxed),
        allocs: Default::default(),
        pbatch: VArr::new(1 << 26),
        firsts: Default::default(),
        old: Phase::new(pre::Old::default()),
        libopt: o.libopt,
        bck: if making { 0 } else { o.bck },
        nll: o.nll,
        ub: if making { !o.bare } else { o.asserts && !o.routines },
        opt: if making {
            opt::Opt { on: o.opt.on & !opt::WRAP | if o.bare { opt::WRAP } else { 0 }, ..o.opt }
        } else {
            o.opt
        },
        short: if o.opt.has(opt::INLINE) && !o.bin.is_empty() {
            8 * o.opt.limit
        } else {
            0
        },
        done: Default::default(),
        nakeds: Default::default(),
        gats: Default::default(),
        target,
        features: o.features.clone(),
        pw,
        pk,
        src,
        toks,
        syms: Phase::new(lex::Syms::new(len, nsym)),
        path: input.to_string(),
        files: load::Files::new(at, len),
        vispaths: Default::default(),
        lifes: Default::default(),
        lifeq: Default::default(),
        exports: Default::default(),
        libs: Default::default(),
        others: Phase::new(true),
        staged: Phase::new(0),
        has_static: Phase::new(false),
        lasts: Default::default(),
        bigs: Default::default(),
        galloc: Default::default(),
        customs: Default::default(),
        std: Default::default(),
        unseen: Phase::new(Unseen { name: false, alloc: NONE, std: NONE }),
        definers: Default::default(),
        aliased: Default::default(),
        kdefs: Default::default(),
        uses: Default::default(),
        oimpls: Default::default(),
        dumps: Default::default(),
        forced: Default::default(),
        reading: Default::default(),
        weaks: Default::default(),
        marks: Default::default(),
        later: Default::default(),
        bare: Default::default(),
        owned: Default::default(),
        ctors: Default::default(),
        tys: VArr::new(LOCAL as usize),
        strict: Phase::new(false),
        said: Default::default(),
        unsure: Default::default(),
        cmarks: Default::default(),
        stabs: Default::default(),
        lintat: Default::default(),
        docmacs: Default::default(),
        lint: Default::default(),
        lay: VArr::new(LOCAL as usize),
        tylist: VArr::new(cap * 2),
        tymap: Default::default(),
        gp: VArr::new(LOCAL as usize),
        appoff: VArr::new(LOCAL as usize),
        offs: VArr::new(1 << 26),
        shapes: VArr::new(1 << 24),
        dynuse: Default::default(),
        dynb: VArr::new(LOCAL as usize),
        shapemap: Default::default(),
        vtabs: Default::default(),
        lxi: VArr::new(LOCAL as usize),
        lxs: VArr::new(LOCAL as usize),
        insts: VArr::new(1 << 26),
        instmap: Default::default(),
        gbodies: VArr::new(cap),
        wclos: Default::default(),
        wbodies: Default::default(),
        arena: if threads > 2 {
            VArr::new(1 << 31)
        } else {
            VArr::large(1 << 31)
        },
        clos: VArr::new(cap),
        leaks: Default::default(),
        wheres: Default::default(),
        binders: Default::default(),
        flats: Default::default(),
        aldyns: Default::default(),
        procmac: Phase::new(o.procmac),
        testing: Phase::new(o.test),
        tests: Default::default(),
        lates: Mutex::new(vec![]),
        seen: Default::default(),
        fnobjs: Default::default(),
        modules: VArr::new(cap),
        globs: VArr::new(cap),
        fields: VArr::new(cap),
        adts: VArr::new(cap),
        variants: VArr::new(cap),
        fns: VArr::new(cap),
        consts: VArr::new(cap),
        aliases: VArr::new(cap),
        imports: VArr::new(cap),
        steps: VArr::new(cap),
        impls: VArr::new(cap),
        lib_impls: VArr::new(cap),
        assoc: VArr::new(cap),
        names: Phase::new(Names::new()),
        patsym: VArr::new(cap),
        odds: Default::default(),
        selfj: Default::default(),
        cands: VArr::new(cap),
        inners: VArr::new(cap),
        traits: VArr::new(cap),
        bounds: VArr::new(cap * 4),
        timpls: VArr::new(cap),
        iitems: VArr::new(cap * 4),
        tsym: VArr::new(cap),
        titems: VArr::new(cap),
        crowds: crowd::Crowds::new(o.crowds),
        layout: o.layout,
        atys: VArr::new(cap),
        ready: Phase::new(0),
        sigs: Phase::new(false),
        core: Default::default(),
        prel: Phase::new(0),
        prelc: Phase::new([0; 4]),
        prels: Phase::new([0; 4]),
        intrm: Phase::new(NONE),
        lang: Phase::new([0; LANGS.len()]),
        dfn0: Phase::new(u32::MAX),
        adtb: Phase::new(false),
        wfs: false.into(),
        kinsts: VArr::new(1 << 24),
        kmap: Default::default(),
        declared: Default::default(),
        cells: Default::default(),
        klock: Default::default(),
        halt: false.into(),
        cbodies: Default::default(),
        cnums: Default::default(),
        kbodies: VArr::new(cap),
        sels: VArr::new(1 << 26),
        selmap: Default::default(),
        dr: Phase::new(false),
        alloc: Default::default(),
        mayd: Phase::new(drops),
        noisy: Default::default(),
        packed: Default::default(),
        unions: Default::default(),
        dflts: Default::default(),
        hc: Phase::new(false),
        stands: Phase::new(vec![]),
        nds: VArr::new(LOCAL as usize),
        dtarget: [VArr::new(LOCAL as usize), VArr::new(LOCAL as usize)],
        objs: VArr::new(1 << 24),
        objlock: Default::default(),
        strs: Default::default(),
        main: Phase::new(u32::MAX),
        start: Phase::new(NONE),
        nstr0: Phase::new(0),
        nstr1: Phase::new(0),
        tails: VArr::new(LOCAL as usize),
        nsym: Phase::new(0),
        side: Phase::new(std::ptr::null_mut()),
        sources: Phase::new(std::ptr::null_mut()),
        told: Default::default(),
        bodies: Default::default(),
        ready_lines: Default::default(),
        mac: Box::new(mac::Shared::new(load::MADE + mac::PRELUDE.len() + 128, cap)),
        cfg: Default::default(),
        root: Phase::new(0),
        base: Default::default(),
        direct: Phase::new(0),
        loud: o.loud,
        codeless: o.bin.is_empty() && o.rlib.is_empty() && o.ll.is_empty(),
        symbols: o.symbols,
        lines: o.lines || making && target.unwinds(),
        unwind: o.unwind || making && target.unwinds(),
        unwinds: o.target.unwinds(),
        aborts: o.aborts,
        uws: [const { std::sync::atomic::AtomicU32::new(NONE) }; 4],
        rt: o.routines,
        report: NONE.into(),
        lax: Default::default(),
        paths: Default::default(),
        recs: Default::default(),
        crates: Phase::new(vec![]),
        has_externs: Phase::new(false),
        e15: Phase::new((false, false)),
        given,
    };
    let g: &'static G = Box::leak(Box::new(g));
    let r = guard(|| {
        g.syms.get_mut().text_at(&g.mac.text.0, g.src, o.edition.as_str() >= "2021");
        g.syms.get_mut().e15 = o.edition == "2015";
        g.syms.get_mut().e24 = o.edition == "2024";
        g.syms.get_mut().blocks = unsafe { toks.add(2 * lex::XMAX) };
        if g.lines {
            g.syms.get_mut().places = (toks, util::reserve(X0 as usize * 4) as *mut u32);
        }
        // Before any name is seen: these have fixed numbers.
        match &base {
            Some(b) => b
                .load_syms(g)
                .unwrap_or_else(|e| fail(0, format!("cannot read `{}`: {e}", b.path))),
            None => g.syms.known(),
        }
    });
    if let Err(e) = r {
        report(g, &e);
        return 1;
    }
    // With several threads, one does this while the others lex.
    let rest = || {
        guard(|| {
            match &base {
                None => builtin(g),
                Some(b) => b.load(g).unwrap_or_else(|e| fail(0, format!("cannot read `{}`: {e}", b.path))),
            }
            let foreign = pm::enter(g, &procs);
            if *g.mac.procs {
                g.note_foreign();
            }
            let n = |l: usize| l as u32;
            *g.base.get_mut() = image::Base {
                fns: n(g.fns.len()),
                consts: n(g.consts.len()),
                adts: n(g.adts.len()),
                aliases: n(g.aliases.len()),
                traits: n(g.traits.len()),
                timpls: n(g.timpls.len()),
                impls: n(g.lib_impls.len()),
                tys: n(g.tys.len()),
                atys: n(g.atys.len()),
                bounds: n(g.bounds.len()),
                macs: n(g.mac.list.len()),
                objs: n(g.objs.len()).max(1),
                insts: n(g.insts.len()),
                clos: n(g.clos.len()),
                kinsts: n(g.kinsts.len()),
                tok: at.toks as u32,
                xtok: g.mac.xnext.0.load(Relaxed) as u32,
                dr: base.as_ref().is_some_and(|b| b.drops()),
            };
            g.old.get_mut().making = making;
            if making {
                g.old.get_mut().modules = u32::MAX;
            }
            // No code of an image fits if the program is made otherwise.
            let bare = base.as_ref().is_some_and(|b| b.bare());
            if g.opt.has(opt::WRAP) != bare || g.ub == bare {
                g.old.mask.fetch_or(pre::CHECKS, Relaxed);
            }
            if !o.pre || !o.loud {
                g.old.mask.fetch_or(pre::ALL, Relaxed);
            }
            if g.objs.len() == 0 {
                g.objs.push(Box::into_raw(Box::new(Obj {
                    unset: vec![],
                    bytes: vec![],
                    relocs: vec![],
                    align: 1,
                    cst: false,
                    own: NONE,
                    var: false,
                    val: false,
                })));
            }
            let root = g.modules.push(Module::default());
            *g.root.get_mut() = root;
            // Core is the first crate of all.
            if o.lib && o.name == "core" && base.is_none() {
                *g.core.get_mut() = (root, u32::MAX);
                g.names.get_mut().reserve(1);
                g.names.set(0, lex::s::CORE, 0, mkdef(d::MOD, root));
            }
            if inside() && base.is_some() && matches!(&o.name[..], "alloc" | "std") {
                g.names.get_mut().reserve(1);
                g.names.set(0, g.sym_of(&o.name, false), 0, mkdef(d::MOD, root));
            }
            // Macros of the crate say `$crate`; that is a name above all crates.
            let dollar = g.new_text(b"$crate");
            g.names.get_mut().reserve(64 + externs.len()); // also for the macros of `core`
            g.names.set(0, dollar, 0, mkdef(d::MOD, root));
            if o.lib && g.crates.iter().any(|c| (&c.name, &c.metadata) == (&o.name, &o.metadata)) {
                fail(
                    0,
                    format!(
                        "the current crate is indistinguishable from one of its dependencies: it has the same \
                        crate-name `{}` and was compiled with the same `-C metadata` arguments, so this will result \
                        in symbol conflicts between the two",
                        o.name
                    ),
                );
            }
            let mut cfgs = o.cfgs.clone();
            if !o.lib && g.unwind {
                if let Some(c) = g
                    .crates
                    .iter()
                    .rev()
                    .take_while(|c| c.name != "std")
                    .find(|c| c.has("panic=\"abort\""))
                {
                    fail(
                        0,
                        format!(
                            "the crate `{}` requires panic strategy `abort` which is incompatible with this \
                            crate's strategy of `unwind`",
                            c.name
                        ),
                    );
                }
            }
            if !trusted {
                cfgs.splice(
                    0..0,
                    target.cfgs(
                        o.asserts && !making,
                        !g.opt.has(opt::WRAP) && !making,
                        g.ub && !making,
                        g.unwind,
                        &o.features,
                    ),
                );
            }
            g.crates.get_mut().push(Crate {
                id: 0,
                name: o.name.clone(),
                metadata: o.metadata.clone(),
                edition: o.edition.clone(),
                cfgs: cfgs.iter().flat_map(|c| [c, "\0"]).collect::<String>().leak(),
                outer: o.outer,
                remap: o.remap.clone(),
                externs,
                root,
                dollar,
                tok: g.base.tok,
                xtok: g.base.xtok,
                libs: o.libs.clone(),
                procs: procs.iter().map(|p| (p.name.clone(), p.path.clone())).collect(),
                vars: if inside() || procs.is_empty() && g.crates.iter().all(|c| c.procs.is_empty()) {
                    String::new()
                } else {
                    pm::vars(&g)
                },
                feats: 0,
                named: "",
                limit: 0,
                params: 0,
            });
            if !making {
                let l = g
                    .crates
                    .iter()
                    .filter(|c| c.root != root && !g.in_lib(c.root) && c.has("ub_checks") != g.ub)
                    .map(|c| c.root)
                    .collect();
                g.old.get_mut().odd = l;
            }
            for (n, id) in &g.crates.last().unwrap().externs {
                let m = g.crates.iter().find(|c| c.id == *id).unwrap().root;
                g.names.set(root, EXT | g.sym_of(n, false), 0, mkdef(d::MOD, m));
            }
            g.names.get_mut().reserve(foreign.len());
            for (p, m) in procs.iter().zip(foreign) {
                // It takes the place of the one in `proc_macro`, which has no rules.
                if p.name == "<quote>" {
                    let q = mac::MACSYM | g.sym_of("quote", false);
                    if let Some(c) = g.crates.iter().find(|c| c.name == "proc_macro" && c.metadata == "std") {
                        let x = g.names.get(m, q).ty;
                        g.names.set(c.root, q, 0, x);
                    }
                    continue;
                }
                g.names.set(root, EXT | g.sym_of(&p.name, false), 0, mkdef(d::MOD, m));
            }
            *g.others.get_mut() =
                making || !g.only_std() || !g.crates.last().unwrap().externs.is_empty() || !procs.is_empty();
            *g.staged.get_mut() = if g
                .crates
                .iter()
                .any(|c| c.root >= g.old.modules && c.root != root && c.feats & mac::STAGED != 0)
            {
                root
            } else {
                g.old.modules
            };
            *g.e15.get_mut() = (o.edition == "2015", g.crates.iter().any(|c| c.edition == "2015"));
            if base.is_some() && g.core.0 != 0 {
                prelude_of(g, &o.edition);
            }
            if base.is_some() {
                *g.mac.log.get_mut() = vec![(g.base.tok, 0), (g.base.xtok, 0)];
            }
        })
    };
    mark!("setup");
    subt("setup");
    let r = guard(|| {
        load::load(
            g,
            rest,
            at,
            len,
            if base.is_none() && inside() {
                concat!(
                    include_str!("lib/intrins.rs"),
                    include_str!("lib/simd.rs"),
                    "#[cfg(not(target_family = \"wasm\"))] mod pers_ { use crate::{intrinsics_::imp::*, \
                        prelude::v1::*};\n",
                    include_str!("lib/pers.rs"),
                    "}\n"
                )
            } else {
                ""
            },
            &mut threads,
            more && !one,
        )
    });
    mark!("lex");
    subt("lex");
    let r = r.and_then(|r| r).and_then(|chunks| {
        guard(|| {
            subt("-");
            if g.syms.macs.load(Relaxed) {
                *g.side.get_mut() = unsafe { toks.add(lex::XMAX) };
                if g.lines {
                    *g.sources.get_mut() = util::reserve((lex::XMAX - X0 as usize) * 4) as *mut u32;
                }
                if !*g.mac.core {
                    let p = X0 as usize - mac::PTOKS;
                    let n = mac::lex_prelude(src.as_ptr(), load::MADE, unsafe { toks.add(p) }, &g.syms);
                    mac::prelude(g, p as u32, n as u32);
                }
            }
            *g.nsym.get_mut() = g.syms.count();
            collect::collect(g, chunks, threads);
            #[cfg(debug_assertions)]
            g.check_places();
            if g.core.0 == *g.root {
                lang_items(g);
                subt("lang items");
            } else if g.feat(mac::LANGI) {
                let l = g.lang.get_mut();
                for i in g.base.traits as usize..g.traits.len() {
                    let t = &g.traits[i];
                    if t.lang != 0 {
                        if l[t.lang as usize - 1] != 0 {
                            fail(t.tok, "found duplicate lang item");
                        }
                        l[t.lang as usize - 1] = i as u32;
                    }
                }
                for i in g.base.adts as usize..g.adts.len() {
                    let t = &g.adts[i];
                    if t.lang != 0 {
                        if l[t.lang as usize - 1] != 0 {
                            fail(t.tok, "found duplicate lang item");
                        }
                        l[t.lang as usize - 1] = i as u32;
                    }
                }
            } else if let Some(t) = (g.base.traits as usize..g.traits.len())
                .map(|i| &g.traits[i])
                .filter(|t| t.lang != 0)
                .map(|t| t.tok)
                .chain(
                    (g.base.adts as usize..g.adts.len())
                        .map(|i| &g.adts[i])
                        .filter(|a| a.lang != 0)
                        .map(|a| a.tok),
                )
                .next()
            {
                fail(t, "the attribute `lang` is for the library only");
            }
            // Files that macros name may have added some.
            *g.nsym.get_mut() = g.syms.count();
            *g.files.known.get_mut() = assets;
            g.assets();
            if !o.rlib.is_empty() {
                link::statics(g);
            }
            if !o.lib {
                *g.has_static.get_mut() = !link::natives(g, &|_| Some(String::new())).1.is_empty();
            }
            *g.nsym.get_mut() = g.syms.count();
            *g.dfn0.get_mut() = g.fns.len() as u32;
            *g.direct.get_mut() = if g.connect() { u32::MAX } else { g.base.fns };
            if !inside() && g.crates.iter().any(|c| c.name == "test" && c.metadata == "std") {
                test_named(g);
            }
            subt("imports");
        })
    });
    if r.is_err() && g.renamed() {
        return AGAIN;
    }
    if r.is_err() && named(g) {
        return MORE;
    }
    if let Err(e) = r {
        report(g, &e);
        return 1;
    }
    let nt: usize = g.files.cuts.iter().map(|c| c.n as usize).sum();
    let len: usize = g.files.cuts.iter().map(|c| c.e - c.s).sum();
    mark!("collect");
    let again = || DROPS.load(Relaxed) || !load::WANTED.lock().unwrap().is_empty();
    let r = guard(|| signatures(g, threads, o.lib));
    if lacking() {
        return MORE;
    }
    if again() {
        return AGAIN;
    }
    if let Err(e) = r {
        if superfluous(g, o, std::slice::from_ref(&e)) {
            return MORE;
        }
        report(g, &e);
        return 1;
    }
    lint::start(g, o.lib);
    *g.strict.get_mut() = mention::strict(g);
    mark!("sigs");
    if one {
        threads = wanted;
    }
    let mut lib: &mut [u8] = &mut [];
    if o.lib && (trusted || !(o.rlib.is_empty() && o.rmeta.is_empty())) {
        if let Err(e) = guard(|| {
            let files = g.files.list();
            // Those of the attributes too: on another image they are given with the text.
            let libs = link::own_libs(g);
            let c = g.crates.get_mut().last_mut().unwrap();
            c.id = crate_id(g, c, &libs, &files);
            if g.core.0 == *g.root || g.all_of_std() {
                names_that_drop(g);
            }
            if g.all_of_std() {
                flat_preludes(g);
            }
            if g.old.making {
                let errs = pre::make(g, threads, C::new(1 << 28, 1 << 20), |c, from| {
                    let (l, errs) = (Mutex::new(vec![(0, c)]), Mutex::new(vec![]));
                    l.lock().unwrap().extend((1..threads).map(|w| (w, C::new(1 << 28, 1 << 18))));
                    instances(g, &l, &g.pbatch, &AtomicUsize::new(from), false, &errs);
                    let mut l = l.into_inner().unwrap();
                    l.sort_unstable_by_key(|x| x.0);
                    let mut l = l.into_iter().map(|x| x.1);
                    let mut c = l.next().unwrap();
                    // All into one: an image has the code of one worker.
                    let by: Vec<[u32; 4]> = std::iter::once([0; 4]).chain(l.map(|x| c.absorb(x))).collect();
                    g.pbatch.set_len(g.insts.len());
                    for i in from..g.insts.len() {
                        let b = g.pbatch.at(i);
                        let [at, r, u, p] = by[b.worker as usize - g.old.parts.len()];
                        *b = link::Batch {
                            worker: g.old.parts.len() as u32,
                            start: b.start + at,
                            end: b.end + at,
                            r0: b.r0 + r,
                            r1: b.r1 + r,
                            u0: b.u0 + u,
                            u1: b.u1 + u,
                            p0: b.p0 + p,
                            p1: b.p1 + p,
                            ..*b
                        };
                    }
                    (c, errs.into_inner().unwrap())
                });
                if std::env::var_os("PRE").is_some() {
                    eprintln!("{} instances, {} not made:", g.insts.len(), errs.len());
                    for e in &errs {
                        report(g, e);
                    }
                }
            }
            lib = image::save(g, base.as_ref(), threads, trusted || o.repro, trusted);
            subt("image");
            if let (true, Some(b)) = (g.all_of_std(), &base) {
                lib = image::bundle(lib, b, threads);
            }
            // What opaque types are is forgotten: these bodies are read again.
            *g.reading.lock().unwrap() = Default::default();
            g.lates.lock().unwrap().clear();
        }) {
            report(g, &e);
            return 1;
        }
        mark!("image");
        // Upstream has checked its bodies, and what cannot be compiled is told where it is used. `PRE=1` checks them.
        if inside() && std::env::var_os("PRE").is_none() && !o.rlib.is_empty() {
            return match image::write(&o.rlib, lib, false) {
                Ok(()) => 0,
                Err(e) => {
                    opts::error(&format!("cannot write `{}`: {e}", o.rlib), "");
                    1
                }
            };
        }
        if trusted {
            let r = image::write(&o.rlib, lib, false).is_err();
            subt("image written");
            return r as i32;
        }
    }
    // Without a program to write, bodies are only checked.
    let check = o.bin.is_empty();
    // Bodies: parse, check, lower and generate code, one function at a time, batches in parallel.
    let nf = g.fns.len().min(*g.dfn0 as usize);
    let mut batches: Vec<link::Batch> = vec![];
    {
        let f = g.base.fns as usize;
        let (mut f0, mut cost) = (f, 0);
        for f in f..nf {
            let b = g.fns[f].body;
            if b != 0 {
                cost += 40 + (g.tok(b) >> 6);
            }
            if cost > 6000 || f + 1 == nf || b != 0 && g.layout.is_some() {
                batches.push(link::Batch { f0: f0 as u32, f1: f as u32 + 1, ..Default::default() });
                f0 = f + 1;
                cost = 0;
            }
        }
    }
    let fnpos: VArr<(u32, u32)> = VArr::new(nf + 1);
    fnpos.set_len(nf);
    let done: VArr<link::Batch> = VArr::new(batches.len() + 1);
    done.set_len(batches.len());
    let next = AtomicUsize::new(0);
    let (cut, next_cut) = (g.cut_items(), AtomicUsize::new(0));
    let formed = fx::formed::Items::new();
    let errs: Mutex<Vec<CompileError>> = Mutex::new(vec![]);
    // What `type A = impl Tr` is must be known before a type with it in a field is used.
    let defs: Vec<u32> = if g.aliased.load(Relaxed) {
        (g.base.fns..g.fns.len() as u32)
            .filter(|f| fx::opaque::defines(g, *f))
            .collect()
    } else {
        vec![]
    };
    if g.aliased.load(Relaxed) {
        let mut fx = fx::Fx::new(g);
        for &f in &defs {
            if let Err(mut e) = own_body(g, f, &mut fx) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
                fx = fx.anew();
            } else if g.fns[f as usize].np == 0 {
                fnpos.set(f as usize, (link::LATE, g.instance(f, g.intern_tuple(&[]), 0)));
            }
        }
        if errs.lock().unwrap().is_empty() {
            if let Err(mut e) = guard(|| {
                g.undefined();
                fx::opaque::check(g, &mut fx);
                reveal_impls(g);
            }) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
            }
        }
        for t in g.later.lock().unwrap().iter().filter(|t| g.adt(**t).is_some_and(|a| a.np == 0)) {
            if let Err(mut e) = guard(|| g.layout(*t)) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
            }
        }
    }
    if !g.dumps.lock().unwrap().is_empty() && errs.lock().unwrap().is_empty() {
        errs.lock().unwrap().extend(dump::layouts(g).into_iter().map(|mut e| {
            g.blame(&mut e);
            e
        }));
    }
    let cgs: Mutex<Vec<(usize, C)>> = Mutex::new(vec![]);
    let (next1, ready) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let seen = seen(g);
    g.seen.store(seen, Relaxed);
    let idle = if check || o.routines {
        vec![]
    } else {
        uncalled::find(g, nf as u32)
    };
    let idle = |f: u32| idle.get((f - g.base.fns) as usize).is_some_and(|x| *x);
    subt("fns that nobody calls");
    // Threads that have nothing to do while a single batch is compiled.
    let spare = if batches.len() != 1 {
        0
    } else if more {
        8
    } else {
        threads
    };
    par(threads.min(batches.len()), |w| {
        let mut fx = fx::Fx::new(g);
        let mut inl = (g.opt.has(opt::INLINE) && !check).then(|| inline::Inl::new(g));
        let mut c = C::new(nt * 64 + (1 << 28), len / 5 / threads);
        // What may be taken in is read before the others.
        if g.short != 0 {
            loop {
                let i = next1.fetch_add(1, Relaxed);
                if i >= batches.len() {
                    break;
                }
                for f in batches[i].f0..batches[i].f1 {
                    let x = &g.fns[f as usize];
                    if x.body == 0 || x.np == 0 && !g.is_short(f) || x.opaques != 0 {
                        continue;
                    }
                    match guard(|| {
                        fx.func(f as usize);
                        fx.publish();
                    }) {
                        Ok(()) => g.gbodies.set(f as usize, fx.b.keep(g)),
                        Err(mut e) => {
                            if e.tok == 0 {
                                e.tok = fx.lost(f);
                            }
                            g.blame(&mut e);
                            errs.lock().unwrap().push(e);
                            fx = fx.anew();
                        }
                    }
                    fnpos.set(f as usize, (link::LATE, 0));
                }
                ready.fetch_add(1, Release);
            }
            while ready.load(Acquire) < batches.len() {
                std::thread::yield_now();
            }
            if !errs.lock().unwrap().is_empty() {
                inl = None;
            }
        }
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= batches.len() {
                break;
            }
            let mut b = batches[i];
            c.begin();
            (b.worker, b.start, b.r0, b.u0, b.p0) = (
                (w + g.old.parts.len()) as u32,
                c.code().n as u32,
                c.relocs().len() as u32,
                c.unw().frs.len() as u32,
                c.sites().count(),
            );
            for f in b.f0..b.f1 {
                if g.fns[f as usize].body == 0 || defs.contains(&f) {
                    continue;
                }
                if check {
                    if let Err(mut e) = guard(|| {
                        fx.func(f as usize);
                        fx.publish();
                    }) {
                        if e.tok == 0 {
                            e.tok = fx.lost(f);
                        }
                        g.blame(&mut e);
                        errs.lock().unwrap().push(e);
                        fx = fx.anew();
                    }
                    continue;
                }
                if g.short != 0 && g.fns[f as usize].np != 0 && g.fns[f as usize].opaques == 0 || g.is_short(f) {
                    continue;
                }
                if g.fns[f as usize].opaques != 0 {
                    match own_body(g, f, &mut fx) {
                        Ok(()) => {
                            if g.fns[f as usize].np == 0 {
                                fnpos.set(
                                    f as usize,
                                    (
                                        link::LATE,
                                        if idle(f) {
                                            uncalled::UNMADE
                                        } else {
                                            g.instance(f, g.intern_tuple(&[]), 0)
                                        },
                                    ),
                                );
                            }
                        }
                        Err(mut e) => {
                            g.blame(&mut e);
                            errs.lock().unwrap().push(e);
                            fx = fx.anew();
                        }
                    }
                    continue;
                }
                if g.fns[f as usize].np != 0 || idle(f) {
                    // Generic: check once, keep the IR; instances are generated later. So too one that nobody calls.
                    if g.fns[f as usize].np == 0 {
                        fnpos.set(f as usize, (link::LATE, uncalled::UNMADE));
                    }
                    match guard(|| {
                        fx.func(f as usize);
                        fx.publish();
                        if g.fns[f as usize].np == 0 {
                            mention::values(g, &fx.b.ir());
                        }
                    }) {
                        Ok(()) => g.gbodies.set(f as usize, fx.b.keep(g)),
                        Err(mut e) => {
                            if e.tok == 0 {
                                e.tok = fx.lost(f);
                            }
                            g.blame(&mut e);
                            errs.lock().unwrap().push(e);
                            fx = fx.anew();
                        }
                    }
                    continue;
                }
                let r = guard(|| {
                    fx.func(f as usize);
                    // With opaque types it is compiled after all bodies are checked, as an instance.
                    if fx.opqs {
                        fx.publish();
                        g.gbodies.set(f as usize, fx.b.keep(g));
                        g.lates.lock().unwrap().push(f);
                        return (link::LATE, g.instance(f, g.intern_tuple(&[]), 0));
                    }
                    if fx.b.deadb {
                        mention::note(g, &fx.b.ir());
                    }
                    fx.p = 0;
                    if *DUMP {
                        fx.b.ir().dump(g, g.name(g.fns[f as usize].name));
                    }
                    c.depth(0);
                    if let Some(x) = inl.as_ref().filter(|_| spare > 1 && fx.b.gcalls.len() >= 32) {
                        let l = glob::showing(seen, || x.wishes(&fx.b.ir()));
                        if l.len() >= 32 {
                            let next = AtomicUsize::new(0);
                            par(spare.min(l.len() / 8), |_| {
                                let mut x = inline::Inl::new(g);
                                loop {
                                    let i = next.fetch_add(1, Relaxed);
                                    if i >= l.len() {
                                        break;
                                    }
                                    let _ = guard(|| glob::showing(seen, || x.ahead_of(l[i].0, l[i].1)));
                                }
                            });
                        }
                    }
                    let better = match guard(|| {
                        inl.as_mut().and_then(|x| glob::showing(seen, || x.top(f as u32, &fx.b.ir())))
                    }) {
                        // What it calls has a constant without a value: that is for the instance to say.
                        Err(_) if ceval::ran() && *g.main != u32::MAX && !g.old.making => {
                            inl = None;
                            None
                        }
                        r => r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e))),
                    };
                    if *DUMP {
                        if let Some(k) = &better {
                            k.dump(g, "better");
                        }
                    }
                    (i as u32, c.func(g, &better.unwrap_or(fx.b.ir()), f == *g.main).0)
                });
                match r {
                    Ok(q) => fnpos.set(f as usize, q),
                    Err(mut e) => {
                        if e.tok == 0 {
                            e.tok = fx.lost(f);
                        }
                        g.blame(&mut e);
                        errs.lock().unwrap().push(e);
                        fx = fx.anew();
                    }
                }
            }
            (b.end, b.r1, b.u1, b.p1, b.fit) =
                (c.code().n as u32, c.relocs().len() as u32, c.unw().frs.len() as u32, c.sites().count(), c.need());
            done.set(i, b);
        }
        while let Some(x) = cut.get(next_cut.fetch_add(1, Relaxed)) {
            if let Err(mut e) = guard(|| g.check_cut(*x)) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
            }
        }
        if g.bck != 0 && errs.lock().unwrap().is_empty() {
            formed.check(g, &mut fx);
        }
        cgs.lock().unwrap().push((w, c));
    });
    subt("batches");
    // What a C library may ask for of other crates.
    if !check && errs.lock().unwrap().is_empty() {
        if let Err(e) = guard(|| {
            link::sections(g).iter().for_each(|x| {
                for c in &x.members {
                    ceval::need(g, *c as usize);
                }
            })
        }) {
            errs.lock().unwrap().push(e);
        }
    }
    if *g.has_static && !check && errs.lock().unwrap().is_empty() {
        if let Err(e) = guard(|| {
            for f in g.far_exports() {
                if f & attr::OWN != 0 {
                    ceval::need(g, (f & !attr::OWN) as usize);
                } else {
                    fnpos.set(f as usize, (link::LATE, g.instance(f, t::UNIT, 0)));
                    g.lates.lock().unwrap().push(f);
                }
            }
        }) {
            errs.lock().unwrap().push(e);
        }
    }
    if let Err(mut e) = guard(|| {
        attrform::doc_macros(g);
        attrform::forbids(g)
    }) {
        g.blame(&mut e);
        errs.lock().unwrap().push(e);
    }
    if let Err(mut e) = guard(|| life::bodies(g)) {
        g.blame(&mut e);
        errs.lock().unwrap().push(e);
    }
    if g.bck != 0 && errs.lock().unwrap().is_empty() {
        errs.lock().unwrap().extend(formed.errors().into_iter().map(|mut e| {
            g.blame(&mut e);
            e
        }));
    }
    {
        let mut errs = errs.lock().unwrap();
        if errs.is_empty() {
            errs.append(&mut g.lasts.lock().unwrap());
        }
    }
    // Last, so that a file that has other errors tells them.
    if *g.main == u32::MAX
        && !o.lib
        && !o.cdylib
        && !(g.feat(mac::NOMAIN) && g.target.arch == target::Arch::Wasm32)
        && errs.lock().unwrap().is_empty()
    {
        let _ = guard(|| {
            foreign_main(g);
            fail(
                end_of_root(g),
                if g.modules[*g.root as usize].globs != 0 && g.clash(*g.root, lex::s::MAIN, 1) {
                    "`main` is ambiguous"
                } else if g.feat(mac::NOMAIN) {
                    no_main(g)
                } else {
                    "`main` function not found in crate"
                },
            )
        })
        .map_err(|mut e| {
            if e.msg.contains("not found") {
                at_end_of_root(g, &mut e);
            }
            errs.lock().unwrap().push(e);
        });
    }
    if errs.lock().unwrap().is_empty() && g.atys.len() > g.base.atys as usize {
        if let Err(mut e) = guard(|| g.endless()) {
            g.blame(&mut e);
            errs.lock().unwrap().push(e);
        }
    }
    show(true);
    if errs.lock().unwrap().is_empty() {
        if let Err(mut e) = guard(|| g.leaked()) {
            g.blame(&mut e);
            errs.lock().unwrap().push(e);
        }
    }
    let ibatch = &g.pbatch;
    let first = AtomicUsize::new(g.base.insts as usize);
    if errs.lock().unwrap().is_empty() && g.insts.len() > g.base.insts as usize && !check {
        // Little of the program may be its own, and much be found behind it.
        let all = if base.is_none() {
            1
        } else if more {
            8
        } else {
            threads
        };
        let few = cgs.lock().unwrap().len() < all;
        if instances(g, &cgs, ibatch, &first, few, &errs) {
            {
                let mut l = cgs.lock().unwrap();
                for w in l.len()..all {
                    l.push((w, C::new(nt * 64 + (1 << 28), 1 << 16)));
                }
            }
            instances(g, &cgs, ibatch, &first, false, &errs);
        }
    }
    if *g.strict && !check && errs.lock().unwrap().is_empty() {
        errs.lock().unwrap().extend(mention::walk(g, o.lib || o.cdylib));
    }
    subt("instances");
    if lacking() {
        return MORE;
    }
    if again() || lint::late(g) {
        return AGAIN;
    }
    let mut warnings = vec![];
    if errs.lock().unwrap().is_empty() {
        for (e, hard) in lint::finish(g) {
            if hard {
                errs.lock().unwrap().push(e);
            } else {
                warnings.push(e);
            }
        }
    }
    let failed = |errs: &Mutex<Vec<CompileError>>| {
        let mut errs = std::mem::take(&mut *errs.lock().unwrap());
        errs.sort_by_cached_key(|e| (g.order(e.tok), e.msg.clone()));
        errs.dedup_by(|a, b| a.tok == b.tok && a.msg == b.msg && a.at.is_none() && b.at.is_none());
        for e in errs.iter().take(200) {
            report(g, e);
        }
        !errs.is_empty()
    };
    if !errs.lock().unwrap().is_empty() && superfluous(g, o, &errs.lock().unwrap()) {
        return MORE;
    }
    let bad = failed(&errs);
    for e in &warnings {
        tell(g, "warning", e);
    }
    if bad {
        return 1;
    }
    if check {
        mark!("bodies");
        let r = outputs(g, o, lib, &[]);
        mark!("write");
        if time {
            let _ = last;
            eprintln!(
                "{} | total {:.2} ms | {nt} tokens, {} types | {threads} threads",
                times(&marks),
                t0.elapsed().as_secs_f64() * 1e3,
                g.tys.len()
            );
        }
        return r;
    }
    let mut cgs = cgs.into_inner().unwrap();
    cgs.sort_by_key(|c| c.0);
    // Never dropped: what is from an image cannot be.
    let mut cgs = std::mem::ManuallyDrop::new(cgs.into_iter().map(|c| c.1).collect::<Vec<C>>());
    cgs.splice(0..0, g.old.parts.iter().map(|p| C::old(&p.raw)));
    mark!("bodies");
    if o.routines {
        print_routines(g, &cgs, done.slice(0, batches.len()), &fnpos);
        return 0;
    }
    let order = loop {
        let mut miss = vec![];
        let o = match guard(|| link::order(g, &cgs, done.slice(0, batches.len()), &fnpos, ibatch.raw(), &mut miss)) {
            Ok(x) => x,
            Err(e) => {
                report(g, &e);
                return 1;
            }
        };
        subt("order");
        if miss.is_empty() {
            break o;
        }
        subt("made late");
        // Only code and objects of an image have named these instances, whose own code does not do.
        miss.sort_unstable();
        for i in miss {
            if i < g.base.insts {
                g.again(i, 0);
            }
        }
        let l = Mutex::new(vec![(cgs.len() - 1 - g.old.parts.len(), cgs.pop().unwrap())]);
        instances(g, &l, ibatch, &first, false, &errs);
        if failed(&errs) {
            return 1;
        }
        cgs.push(l.into_inner().unwrap().pop().unwrap().1);
    };
    let unsure = std::mem::take(&mut *g.unsure.lock().unwrap());
    if !unsure.is_empty() {
        let l: Vec<u32> = unsure.iter().map(|x| x.0).collect();
        if let Some(i) = link::needed(g, &cgs, &order, &fnpos, &l) {
            report(g, &unsure.iter().find(|x| x.0 == i).unwrap().1);
            return 1;
        }
        if let Some(e) = mention::main(g) {
            report(g, &e);
            return 1;
        }
    }
    if o.map {
        link::show_all(g, &cgs, &order, &fnpos, batches.len());
    }
    // How much there is to link shows only now: the program itself may be small, and what it uses of other crates
    // large. Waking them takes a tenth of a millisecond or two, for which there must be tables to write (`-g`) or much
    // code.
    let threads = if more && order.all.len() >= if g.lines { 256 } else { 4096 } {
        threads.max(8)
    } else {
        threads
    };
    let (p, n) = match guard(|| C::link(g, &cgs, done.slice(0, batches.len()), &fnpos, order, threads)) {
        Ok(x) => x,
        Err(e) => {
            report(g, &e);
            return 1;
        }
    };
    mark!("link");
    if o.map {
        let mut at = 0x1_0000_0400u64;
        for b in done.slice(0, batches.len()) {
            for f in b.f0..b.f1 {
                if g.fns[f as usize].body != 0 {
                    let q = fnpos[f as usize];
                    if q.0 == link::LATE {
                        continue;
                    }
                    println!("{:x} {}", at + (fnpos[f as usize].1 - b.start) as u64, g.name(g.fns[f as usize].name));
                }
            }
            at += (b.end - b.start) as u64;
        }
    }
    let img = unsafe { std::slice::from_raw_parts(p, n) };
    if outputs(g, o, lib, img) != 0 {
        return 1;
    }
    mark!("write");
    if time {
        subt(&format!("{} sets of tables,", fx::MADE.load(Relaxed)));
        let _ = last;
        let total = t0.elapsed().as_secs_f64() * 1e3;
        let lines: usize = g
            .files
            .cuts
            .iter()
            .map(|c| g.src[c.s..c.e].iter().filter(|c| **c == b'\n').count())
            .sum();
        let st = cgs.iter().fold((0, 0, 0, 0, 0), |a, c| {
            (
                a.0 + c.stats().insts,
                a.1 + c.stats().bytes,
                a.2 + c.stats().spills,
                a.3 + c.stats().locals,
                a.4 + c.stats().reglocals,
            )
        });
        eprintln!(
            "{} | total {total:.2} ms | {:.2} Mlines/s, {lines} lines, {nt} tokens, {nf} fns, {} types | ir {} \
            code {} B out {n} B | {threads} threads | spills {} reg {}/{}",
            times(&marks),
            lines as f64 / total / 1e3,
            g.tys.len(),
            st.0,
            st.1,
            st.2,
            st.4,
            st.3
        );
    }
    0
}

fn times(marks: &[(&str, f64)]) -> String {
    marks
        .iter()
        .map(|m| format!("{} {:.2}", m.0, m.1))
        .collect::<Vec<_>>()
        .join("  ")
}
/// Writes all files that were asked for. Removes a file. While it is open its memory stays, and to give that back takes
/// a third of the time that writing takes: a thread does it meanwhile, if the new file has `n` bytes and that is much.
fn remove(path: &str, n: usize) {
    let old = if cfg!(target_os = "linux") && n > 1 << 20 {
        std::fs::File::open(path).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(path);
    if let Some(f) = old {
        util::aside(move || drop(f));
    }
}
fn outputs(g: &G, o: &opts::Opts, lib: &mut [u8], bin: &[u8]) -> i32 {
    use std::os::unix::fs::OpenOptionsExt;
    let one = |f: &str, what: &str, r: std::io::Result<()>| match r {
        Ok(()) => {
            opts::wrote(f, what);
            true
        }
        Err(e) => {
            opts::error(&format!("cannot write `{f}`: {e}"), "");
            false
        }
    };
    if !o.dep.is_empty() {
        if let Err(e) = std::fs::write(&o.dep, load::dep_info(g, &o.about)) {
            opts::error(&format!("error writing dependencies to `{}`: {e}", o.dep), "");
            return 1;
        }
        opts::wrote(&o.dep, "dep-info");
    }
    if !o.dir.is_empty() && std::fs::create_dir_all(&o.dir).is_err() {
        opts::error("failed to find or create the directory specified by `--out-dir`", "");
        return 1;
    }
    // `autocfg`, with which build scripts try what the compiler can, asks for this, only to see whether it fails.
    if !o.ll.is_empty()
        && !one(&o.ll, "llvm-ir", std::fs::write(&o.ll, "; derust does not use LLVM and has no such code.\n"))
    {
        return 1;
    }
    // An image of the library has its time in it all the same: else each program would read all of it.
    let plain = o.repro && !inside();
    if !o.rmeta.is_empty()
        && !one(
            &o.rmeta,
            "metadata",
            if o.lib {
                image::write(&o.rmeta, lib, plain)
            } else {
                std::fs::write(&o.rmeta, "")
            },
        )
    {
        return 1;
    }
    if !o.rlib.is_empty() {
        // Both files are the same.
        if !image::special(&o.rlib) {
            let _ = std::fs::remove_file(&o.rlib);
        }
        if !one(
            &o.rlib,
            "link",
            if o.rmeta.is_empty() || image::special(&o.rlib) || std::fs::hard_link(&o.rmeta, &o.rlib).is_err() {
                image::write(&o.rlib, lib, plain)
            } else {
                Ok(())
            },
        ) {
            return 1;
        }
    }
    if !o.bin.is_empty() {
        let dev = image::special(&o.bin);
        if !dev {
            remove(&o.bin, bin.len());
        }
        if !one(
            &o.bin,
            "link",
            if dev {
                std::fs::write(&o.bin, bin)
            } else {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o755)
                    .open(&o.bin)
                    .and_then(|mut f| util::write_all(&mut f, bin))
            },
        ) {
            return 1;
        }
    }
    0
}

/// Resolves some signatures and publishes their parameter lists. Returns the deferred ones.
fn sig_batch(g: &'static G, fx: &mut fx::Fx, fs: impl Iterator<Item = usize> + Clone, lazy: bool) -> Vec<usize> {
    let mut out = Vec::with_capacity(1024);
    let mut late = vec![];
    for f in fs.clone() {
        fx.reset_sig();
        fx.nolazy = lazy;
        fx.deferred = false;
        fx.signature(f, &mut out);
        // It is read again, from the bounds that it had, and finds out again whether it is `LEAK`.
        if fx.deferred {
            late.push(f);
            g.fns.at(f).vis &= !glob::LEAK;
            if fx.sigf.last().is_some_and(|x| x.0 == f as u32) {
                fx.sigf.pop();
            }
        }
    }
    fx.nolazy = false;
    let base = g.tylist.extend(&out);
    for f in fs {
        let f = g.fns.at(f);
        f.params += base;
    }
    if !fx.sigf.is_empty() {
        let base = g.bounds.extend(&fx.sigb);
        for &(f, b, n) in &fx.sigf {
            let f = g.fns.at(f as usize);
            (f.b0, f.nb) = (base + b, n as u16);
        }
        fx.sigb.clear();
        fx.sigf.clear();
    }
    late
}
/// Resolves function signatures in parallel. Aliases are resolved up front, one after the other; whatever needs a
/// constant evaluated is put aside and done serially, because evaluation memoises into shared tables.
fn fn_signatures(g: &'static G, fx: &mut fx::Fx, threads: usize) {
    let n = g.fns.len().min(*g.dfn0 as usize);
    let first = g.base.fns as usize;
    let threads = threads.min((n - first) / 512 + 1);
    fx.resolve_aliases();
    subt(" aliases");
    if threads == 1 {
        let l = sig_batch(g, fx, first..n, true);
        return late_signatures(g, fx, l);
    }
    let next = AtomicUsize::new(first);
    let late: Mutex<Vec<usize>> = Mutex::new(vec![]);
    let errs: Mutex<Vec<CompileError>> = Mutex::new(vec![]);
    par(threads, |_| {
        let mut fx = fx::Fx::new(g);
        let mut mine = vec![];
        loop {
            let s = next.fetch_add(256, Relaxed);
            if s >= n {
                break;
            }
            match guard(|| sig_batch(g, &mut fx, s..(s + 256).min(n), true)) {
                Ok(l) => mine.extend(l),
                Err(mut e) => {
                    g.blame(&mut e);
                    errs.lock().unwrap().push(e);
                }
            }
        }
        late.lock().unwrap().extend(mine);
    });
    subt(" par");
    if let Some(e) = errs
        .into_inner()
        .unwrap()
        .into_iter()
        .min_by_key(|e| (g.order(e.tok), e.msg.clone()))
    {
        std::panic::resume_unwind(Box::new(e));
    }
    let mut late = late.into_inner().unwrap();
    late.sort_unstable();
    let nlate = late.len();
    late_signatures(g, fx, late);
    subt(&format!(" late({nlate})"));
}
/// Those with constants. Each is finished before the next begins, as such a constant may read signatures too, also one
/// that has been read.
fn late_signatures(g: &'static G, fx: &mut fx::Fx, late: Vec<usize>) {
    for f in late {
        sig_batch(g, fx, f..f + 1, false);
    }
}

/// Prints the time since the previous call when SUBT is set (profiling aid).
pub fn subt(n: &str) {
    static L: Mutex<Option<Instant>> = Mutex::new(None);
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("SUBT").is_some()) {
        return;
    }
    let now = Instant::now();
    if let Some(t) = L.lock().unwrap().replace(now) {
        eprintln!("    {n} {:.2}", (now - t).as_secs_f64() * 1e3);
    }
}

/// Resolves supertraits and other bounds of trait `i`, and those on its associated types.
pub fn trait_bounds(g: &G, i: usize) {
    let g: &'static G = unsafe { &*(g as *const G) };
    let t = *g.traits.at(i);
    if t.state != 0 {
        return;
    }
    g.traits.at(i).state = 1;
    let mut fx = ceval::evaluator(g);
    (fx.rlx, fx.szd, fx.sized) = (0, 0, false);
    fx.implied.clear();
    fx.enter_trait(i as u32, &t);
    let mut l = vec![];
    let (t0, me) = (t, fx.identity(i as u32));
    fx.super_bounds(t.tok, &mut l);
    if fx.rlx & 1 != 0 && fx.relaxes && !g.in_core(t.module) {
        fail(t.tok, "relaxed bounds are not permitted in the bounds of a trait or trait alias");
    }
    // Those on `Self` in a `where` are supertraits too.
    let (mut sup, rest): (Vec<Bound>, Vec<Bound>) = l.into_iter().partition(|b| g.bself(b) == t::PARAM0);
    let ns = sup.len() as u32;
    // So is what is said of an associated type of one of its own: `<Self::A as B>::C: D`.
    let inner = |b: &Bound| {
        let (mut t, mut n) = (g.bself(b), 0);
        while let Tk::Proj(a, x) = g.tys[(t & BASE) as usize] {
            if mods(t) != 0 || t & LOCAL != 0 {
                return false;
            }
            let (tr, x) = (g.atys[a as usize].tr, g.own_split(a, x).0);
            if (t0.t0..t0.t0 + t0.nt).contains(&a) {
                return n > 0 && x == me;
            }
            if tr & OPAQUE != 0 {
                return false;
            }
            n += 1;
            t = g.trargs(tr, &x)[0];
        }
        false
    };
    let (mut imp, mut rest): (Vec<Bound>, Vec<Bound>) =
        rest.into_iter().partition(|b| fx.implied.contains(b) || inner(b));
    // All that is said in an alias is implied by it.
    if t.spec == 3 {
        imp.append(&mut rest);
    }
    if imp.iter().any(|b| b.tr == i as u32) {
        fail(
            t.tok,
            format!(
                "cycle in the supertraits of `{}`: what is said of an associated type names the trait itself",
                g.name(t.name)
            ),
        );
    }
    sup.extend(imp);
    let na = sup.len() as u32;
    // And those on the associated types are as good as written there.
    let own = |b: &Bound| {
        let t = g.bself(b);
        if mods(t) != 0 || t & LOCAL != 0 {
            return None;
        }
        match g.tys[t as usize] {
            Tk::Proj(a, x) if (t0.t0..t0.t0 + t0.nt).contains(&a) && x == me => Some(a),
            _ => None,
        }
    };
    let (its, rest): (Vec<Bound>, Vec<Bound>) = rest.into_iter().partition(|b| own(b).is_some());
    let own: Vec<(u32, Bound)> = its.into_iter().map(|b| (own(&b).unwrap(), b)).collect();
    sup.extend(rest);
    fx.param_bounds(t.gt, &mut sup, true);
    let x = g.traits.at(i);
    (x.b0, x.ns, x.na, x.nb, x.state, x.sized) = (g.bounds.extend(&sup), ns, na, sup.len() as u32, 2, fx.sized);
    if let Some(m) = sup_cycle(g, i, i, i, &mut vec![]) {
        let t = g.traits[m];
        fail(t.tok, format!("cycle in the supertraits of `{}`", g.name(t.name)));
    }
    // An alias holds for whatever has all of it.
    if t.spec == 3 {
        let x = *x;
        let rlx = (fx.rlx & !fx.szd) & !1 | !x.sized as u64;
        let id = g.timpls.push(TImpl {
            tr: i as u32,
            args: me,
            np: t.np,
            b0: x.b0,
            nb: x.nb,
            items: 0,
            next: 0,
            tok: t.tok,
            neg: false,
            part: false,
            konst: t.konst,
            rlx,
            dfl: false,
            par: 0,
        });
        g.names.set(TROWN | i as u32, HEAD | g.head(t::PARAM0), 1, id + 1);
        return ceval::done(fx);
    }
    let (b0, nb) = (x.b0 + na, x.nb - na);
    for f in t.f0..t.f0 + t.nf {
        let f = g.fns.at(f as usize);
        (f.b0, f.nb) = (b0, nb as u16);
    }
    for c in t.c0..t.c0 + t.nc {
        let c = g.consts.at(c as usize);
        (c.b0, c.nb) = (b0, nb);
    }
    for a in t.t0..t.t0 + t.nt {
        let x = g.atys[a as usize];
        if x.name == lex::s::IMPL {
            continue;
        }
        if x.np != 0 || g.tok(x.tok) != lex::k::SEMI {
            fx.gat_decl(i as u32, a);
        }
        if own.iter().any(|x| x.0 == a) {
            let x = g.atys.at(a as usize);
            let mut l = g.bounds.slice(x.b0 as usize, x.nb as usize).to_vec();
            l.extend(own.iter().filter(|x| x.0 == a).map(|x| x.1));
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        }
    }
    ceval::done(fx);
}
/// Do the supertraits of trait `at`, as far as they are read, lead to `i`? The first trait of the cycle; `min` is that
/// of the way so far.
fn sup_cycle(g: &G, i: usize, at: usize, min: usize, seen: &mut Vec<u32>) -> Option<usize> {
    let t = g.traits[at];
    g.bounds
        .slice(t.b0 as usize, t.ns as usize)
        .iter()
        .filter(|b| b.tr & BIND == 0)
        .find_map(|b| {
            if b.tr as usize == i {
                return Some(min);
            }
            if seen.contains(&b.tr) {
                return None;
            }
            seen.push(b.tr);
            sup_cycle(g, i, b.tr as usize, min.min(b.tr as usize), seen)
        })
}
fn traits(g: &'static G) {
    if g.core.0 == *g.root {
        for i in 0..NBT as usize {
            trait_bounds(g, i);
        }
    }
    for i in g.base.traits as usize..g.traits.len() {
        trait_bounds(g, i);
    }
    fn all(g: &G, i: u32, at: u32, l: &mut Vec<(u32, u32)>) {
        let t = &g.traits[at as usize];
        for b in g.bounds.slice(t.b0 as usize, t.ns as usize) {
            if b.tr & BIND == 0 {
                if g.traits[b.tr as usize].spec == 3 {
                    all(g, i, b.tr, l);
                } else {
                    l.push((b.tr, i));
                }
            }
        }
    }
    for i in 0..g.traits.len() as u32 {
        if g.traits[i as usize].spec == 3 {
            all(g, i, i, g.stands.get_mut());
        }
    }
}
/// An impl of a trait of another crate must be for a type of this one: some type in the trait reference, with no type
/// parameter before it that is not within another type.
fn adt_no(g: &G, t: Ty) -> Option<u32> {
    match g.tys[(t & BASE) as usize] {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if mods(t) == 0 => Some(a),
        _ => None,
    }
}

fn orphan(g: &G, tr: u32, args: Ty, im: &Impl) {
    let (tk, neg) = (im.ty_tok, im.neg);
    // What the compiler implements itself is dealt with where that is known.
    if tr >= g.base.traits {
        return;
    }
    let l = g.trargs(tr, &args);
    let adt = |t: Ty| match g.tys[(t & BASE) as usize] {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(a),
        _ => None,
    };
    if tr < NBT && !(neg && !g.in_core(*g.root)) && !adt(l[0]).is_some_and(|a| a < g.base.adts) {
        return;
    }
    if g.is_auto(tr)
        && adt(l[0]).is_none() | (mods(l[0]) != 0)
        && !matches!(g.tys[(l[0] & BASE) as usize], Tk::Param(_))
    {
        fail(
            tk,
            format!(
                "cross-crate traits with a default impl, like `{}`, can only be implemented for a struct/enum type",
                g.name(g.traits[tr as usize].name)
            ),
        );
    }
    // Is that parameter a constant?
    let consts = |i: u32| {
        let (mut n, mut r) = (0, false);
        g.generics(im.gt, |_, q| {
            r |= n == i && g.tok(q - 1) == lex::kw(lex::s::CONST);
            n += 1;
        });
        r
    };
    for t in l {
        // `&T` and `Box<T>` are as local as `T`.
        let mut t = *t;
        loop {
            t = if mods(t) != 0 {
                let (k, i) = g.deref(t);
                if k > MUTREF {
                    break;
                }
                i
            } else {
                match g.tys[t as usize] {
                    Tk::App(a, l, _) if g.funda(a) && a < g.base.adts => g.tylist[l as usize],
                    _ => break,
                }
            };
        }
        if mods(t) != 0 {
            continue;
        }
        match g.tys[t as usize] {
            _ if adt(t).is_some_and(|a| a >= g.base.adts) => return,
            Tk::Dyn(d, _, _) if g.shape(d).0 != NONE && g.shape(d).0 >= g.base.traits => return,
            // What it is may be the parameter itself.
            Tk::Proj(it, a) if g.opaque(it) && g.hasp(a) => fail(
                tk,
                "type parameter of an opaque type must be \
                covered by another type when it appears before the first local type",
            ),
            Tk::Param(i) if !consts(i) => fail(
                tk,
                format!(
                    "type parameter {} must be used as the type parameter for some \
                    local type: only traits defined in the current crate can be implemented for a type parameter",
                    i + 1
                ),
            ),
            _ => {}
        }
    }
    fail(tk, "only traits defined in the current crate can be implemented for types defined outside of the crate");
}
/// Resolves the header of a trait impl and matches its items with the trait's. `link_impl` does the rest.
fn trait_impl(g: &'static G, fx: &mut fx::Fx, im: &Impl) {
    use lex::{k, kw, s};
    fx.reset();
    (fx.p, fx.module, fx.self_ty) = (im.for_tok + 1, im.module, NONE);
    let np = if im.gt != 0 { fx.generics(im.gt, 0, false).1 } else { 0 };
    fx.enter_impl(im, NONE, 0);
    let ty = fx.ty_unsized();
    fx.self_ty = ty;
    let q = fx.p;
    if g.tok(q) & 63 != k::LC && g.tok(q) != kw(s::WHERE) {
        fail(q, "expected `{`");
    }
    fx.p = im.ty_tok;
    let Bound { tr, args } = fx.trait_ref(ty);
    if fx.constrained() {
        fail(im.ty_tok, "associated item constraints are not allowed here");
    }
    if g.traits[tr as usize].spec == 3 {
        fail(im.ty_tok, format!("expected trait, found trait alias `{}`", g.name(g.traits[tr as usize].name)));
    }
    if g.traits[tr as usize].lang == La::TSIZED as u8 + 1 {
        fail(im.ty_tok, "explicit impls for the `Sized` trait are not permitted");
    }
    if g.traits[tr as usize].lang == La::UNSIZE as u8 + 1 {
        fail(im.ty_tok, "explicit impls for the `Unsize` trait are not permitted");
    }
    if g.traits[tr as usize].lang == La::TRANSMUTE as u8 + 1 {
        fail(im.ty_tok, "explicit impls for the `TransmuteFrom` trait are not permitted");
    }
    if g.fn_ptr_trait(tr) {
        fail(im.ty_tok, "explicit impls for the `FnPtr` trait are not permitted");
    }
    if g.innate(tr).is_some() {
        fail(
            im.ty_tok,
            format!("explicit impls for the `{}` trait are not permitted", g.name(g.traits[tr as usize].name)),
        );
    }
    if tr > CLONE && tr < DROP && !g.in_core(im.module) && g.own(im.ty_tok) {
        if !g.feat(mac::UNBOXED) {
            fail(
                im.ty_tok,
                format!("manual implementations of `{}` are experimental", g.name(g.traits[tr as usize].name)),
            );
        }
        g.needs(im.ty_tok, mac::FNTR);
    }
    if fx.p != im.for_tok {
        fail(fx.p, "expected `for`");
    }
    if !fx.deferred && !g.hasj(args) {
        orphan(g, tr, args, im);
    }
    fx.enter_impl(im, tr, args);
    fx.p = q;
    let mut l = vec![];
    (fx.rlx, fx.szd) = (0, 0);
    fx.impl_bounds(im.gt, &mut l);
    if fx.deferred {
        return;
    }
    if !g.settled(args, np, &l) {
        fail(im.gt & !GC, "an impl's type parameter must appear in its trait or type");
    }
    let t = g.traits[tr as usize];
    let name = || g.name(t.name);
    if im.uns && im.neg {
        fail(im.ty_tok, "negative impls cannot be unsafe");
    }
    if (im.uns || im.neg) && name() == "Freeze" && g.in_core(t.module) {
        g.gate(im.ty_tok, "freeze_impls");
    }
    let dangles = (im.gt != 0 || im.uns) && (im.uns && !t.uns || tr == DROP && !im.uns) && dangle(g, im);
    if dangles && !im.uns {
        fail(im.ty_tok, "requires an `unsafe impl` declaration due to `#[may_dangle]` attribute");
    }
    if im.uns && !t.uns && !dangles {
        fail(im.ty_tok, format!("implementing the trait `{}` is not unsafe", name()));
    }
    if !im.uns && t.uns && !im.neg {
        fail(im.ty_tok, format!("the trait `{}` requires an `unsafe impl` declaration", name()));
    }
    if im.neg && im.n != 0 {
        let x = g.items(im)[0].1;
        fail(
            match dk(x) {
                d::FN => g.fns[di(x)].sig - 1,
                d::CONST => g.consts[di(x)].tok,
                _ => di(x) as u32 - 1,
            },
            "negative impls cannot have any items",
        );
    }
    if t.spec & 4 != 0 && im.n != 0 {
        fail(im.ty_tok, "impls for marker traits cannot contain items");
    }
    if im.neg && tr == DROP {
        fail(im.ty_tok, "negative `Drop` impls are not supported");
    }
    if im.konst && !t.konst {
        fail(im.ty_tok, format!("const `impl` for trait `{}` which is not `const`", name()));
    }
    let own = t.tok != 0 && g.own(t.tok);
    if own && g.feat(mac::IMPLR) && !collect::may_impl(g, &t, im.module) {
        fail(im.ty_tok, format!("trait `{}` cannot be implemented here: its `impl` restriction says where", name()));
    }
    if im.part {
        if g.is_auto(tr) {
            fail(im.ty_tok, "impls of auto traits cannot be default");
        }
        // In it the type has the trait, whoever implements it.
        l.push(Bound { tr, args });
    }
    let id = im.id;
    let mut items = vec![0; (t.nf + t.nc + t.nt) as usize];
    let b0 = g.bounds.extend(&l);
    for &(n, x, _) in g.items(im) {
        let tx = {
            let e = g.names.get(TROWN | tr, n);
            if dk(x) == d::ATYPE {
                e.ty
            } else {
                e.val
            }
        };
        let at = || match dk(x) {
            d::FN => g.fns[di(x)].sig - 1,
            d::CONST => g.consts[di(x)].tok - 1,
            d::ATYPE => di(x) as u32 - 1,
            _ => im.ty_tok,
        };
        if tx == 0 || dk(tx) != dk(x) {
            fail(at(), format!("`{}` is not a member of trait `{}`", g.name(n), g.name(t.name)));
        }
        if (dk(tx) == d::CONST || dk(tx) == d::FN && g.fns[di(tx)].inl & collect::NEWFN != 0) && collect::older(g, tx) {
            collect::stable(g, tx, at());
        }
        match dk(x) {
            d::FN => {
                if g.feat(mac::FINALF) && collect::is_final(g, g.fns[di(tx)].sig) {
                    fail(
                        at(),
                        format!(
                            "cannot override `{}` because it already has a `final` definition in the trait",
                            g.name(n)
                        ),
                    );
                }
                let track = g.fns[di(tx)].track;
                let f = g.fns.at(di(x));
                f.track |= track;
                (f.self_ty, f.igt, f.b0, f.nb, f.tr) = (ty, im.gt, b0, l.len() as u16, IMPLF | id);
            }
            d::CONST => {
                let c = g.consts.at(di(x));
                (c.self_ty, c.igt, c.b0, c.nb, c.tr, c.np) = (ty, im.gt, b0, l.len() as u32, IMPLF | id, np);
            }
            _ => {}
        }
        let slot = &mut items[g.iitem(tx, tr) as usize];
        if *slot != 0 {
            fail(
                match dk(x) {
                    d::FN => g.fns[di(x)].sig - 1,
                    d::CONST => g.consts[di(x)].tok - 1,
                    _ => twice_at(g, im.ty_tok, n),
                },
                format!("duplicate definitions with name `{}`", g.name(n)),
            );
        }
        *slot = x;
    }
    let nc = if im.neg {
        items.fill(0);
        0
    } else {
        t.nc
    };
    // Of a crate with specialization `inherit` asks what is missing.
    let spec = g.feat(mac::SPECIAL);
    // Not what is `where Self: Sized`, perhaps: see `Fx::check_impl`.
    let may = |mut q: u32| {
        while !matches!(g.tok(q) & 63, lex::k::SEMI | lex::k::LC | lex::k::EOF) {
            if g.tok(q) == lex::tok(lex::k::IDENT, s::SIZED) {
                return true;
            }
            q += 1;
        }
        false
    };
    if !im.neg && !spec {
        if tr == DROP && items[..t.nf as usize].iter().all(|x| *x == 0) {
            fail(im.ty_tok, "not all trait items implemented, missing: `drop`");
        }
        for i in 0..nc {
            let c = &g.consts[(t.c0 + i) as usize];
            if items[(t.nf + i) as usize] == 0
                && (!has_init(g, c.tok) || collect::bodiless(g, mkdef(d::CONST, t.c0 + i), im.ty_tok))
            {
                fail(im.ty_tok, format!("not all trait items implemented, missing: `{}`", g.name(c.name)));
            }
        }
        for i in 0..t.nt {
            if items[(t.nf + t.nc + i) as usize] == 0
                && g.atys[(t.t0 + i) as usize].name != s::IMPL
                && g.atys[(t.t0 + i) as usize].hid == 0
                && !may(g.atys[(t.t0 + i) as usize].tok)
            {
                fail(
                    im.ty_tok,
                    format!("not all trait items implemented, missing: `{}`", g.name(g.atys[(t.t0 + i) as usize].name)),
                );
            }
        }
        for i in 0..t.nf {
            let f = &g.fns[(t.f0 + i) as usize];
            if items[i as usize] == 0
                && (f.body == 0 && !may(f.sig)
                    || f.body != 0
                        && *g.staged > g.old.modules
                        && collect::bodiless(g, mkdef(d::FN, t.f0 + i), im.ty_tok))
            {
                fail(im.ty_tok, format!("not all trait items implemented, missing: `{}`", g.name(f.name)));
            }
        }
    }
    if !im.neg && !im.part && tr < g.base.traits && *g.staged > g.old.modules {
        if let Some(l) = collect::one_of(g, tr) {
            if !(0..t.nf).any(|i| items[i as usize] != 0 && l.contains(&g.fns[(t.f0 + i) as usize].name)) {
                fail(
                    im.ty_tok,
                    format!(
                        "not all trait items implemented, missing one of: {}",
                        l.iter().map(|n| format!("`{}`", g.name(*n))).collect::<Vec<_>>().join(", ")
                    ),
                );
            }
        }
    }
    let mut dfl = false;
    let l0 = if im.neg {
        vec![]
    } else {
        g.dflts.lock().unwrap().clone()
    };
    if !l0.is_empty() {
        let marks: Vec<Def> = items
            .iter()
            .map(|&x| {
                (x != 0
                    && l0.contains(&match dk(x) {
                        d::FN => g.fns[di(x)].sig,
                        d::CONST => g.consts[di(x)].tok,
                        _ => di(x) as u32,
                    })) as Def
            })
            .collect();
        dfl = marks.contains(&1);
        if dfl {
            items.extend(&marks);
        }
    }
    // Associated types keep their token until `impl_types`; those that are not given are the default.
    for (i, x) in items[(t.nf + t.nc) as usize..(t.nf + t.nc + t.nt) as usize]
        .iter_mut()
        .enumerate()
    {
        *x = if *x == 0 && !spec && !im.neg {
            g.default_type(t.t0 + i as u32, args, np)
        } else {
            0
        };
    }
    fx.rlx &= !fx.szd;
    if fx.rlx != 0 {
        let l1 = g.trargs(tr, &args);
        for t in l1 {
            fx.sized_args(*t, &l, im.ty_tok, false);
        }
        if !inside() {
            fx.open_head(tr, l1, &l, im.ty_tok);
        }
    }
    let head = HEAD | g.head(g.trargs(tr, &args)[0]);
    g.timpls.set(
        id as usize,
        TImpl {
            tr,
            args,
            np,
            b0,
            nb: l.len() as u32,
            items: g.iitems.extend(&items),
            next: head,
            tok: im.ty_tok,
            neg: im.neg,
            part: im.part,
            konst: im.konst || g.in_core(im.module) && !inside(),
            rlx: fx.rlx,
            dfl,
            par: 0,
        },
    );
}
/// Is trait impl `im` for an associated type? What that is has to be known before anything can find the impl.
fn for_proj(g: &G, im: &Impl) -> bool {
    let x = &g.timpls[im.id as usize];
    let t = g.trargs(x.tr, &x.args)[0];
    mods(t) == 0 && matches!(g.tys[t as usize], Tk::Proj(..))
}
/// `plain_head` for all of them. What is in one may depend on others, as in `impl A<<X as B<Self>>::T> for S`, where
/// `X` is `B<S>` if another impl makes `S` an `A<Y>`.
fn plain_heads(g: &'static G, fx: &mut fx::Fx, impls: &[Impl]) {
    let mut todo: Vec<(&Impl, Ty)> = impls
        .iter()
        .filter(|im| im.for_tok != 0)
        .map(|im| (im, g.timpls[im.id as usize].args))
        .filter(|x| g.hasj(x.1))
        .collect();
    let asked = g.sels.len();
    // Until that is known nobody finds such an impl.
    for (im, args) in &todo {
        let x = g.timpls.at(im.id as usize);
        let mut l = g.trargs(x.tr, args).to_vec();
        for t in l.iter_mut().skip(1) {
            if g.hasj(*t) && !g.hasp(*t) {
                *t = t::NEVER;
            }
        }
        if l.len() > 1 {
            x.args = g.intern_tuple(&l);
        }
    }
    while !todo.is_empty() {
        let (n, mut bad) = (todo.len(), None);
        todo.retain(|(im, args)| match guard(|| plain_head(g, fx, im, *args)) {
            Ok(()) => false,
            Err(e) => {
                bad.get_or_insert(e);
                true
            }
        });
        if todo.len() == n {
            std::panic::resume_unwind(Box::new(bad.unwrap()));
        }
        g.select_again(asked);
    }
}
/// Puts in place of the associated types in the header of trait impl `im`, whose types are `args`, what they are.
fn plain_head(g: &'static G, fx: &mut fx::Fx, im: &Impl, args: Ty) {
    let x = g.timpls.at(im.id as usize);
    fx.reset();
    fx.module = im.module;
    if im.gt != 0 {
        fx.generics(im.gt, 0, false);
    }
    fx.enter_impl(im, NONE, 0);
    fx.p = im.for_tok + 1;
    let new = for_proj(g, im);
    if new && x.tr == DROP {
        fail(im.ty_tok, "the `Drop` trait may only be implemented for local structs and enums");
    }
    x.args = fx.nz(args);
    if g.hasj(x.args) && g.hasp(x.args) {
        // One of a type with parameters, as far as the bounds of the impl tell.
        let t = fx.head_as_bound(x);
        if t & LOCAL == 0 {
            x.args = t;
        }
    }
    orphan(g, x.tr, x.args, im);
    let ty = g.trargs(x.tr, &x.args)[0];
    for &(_, i, _) in g.items(im) {
        match dk(i) {
            d::FN => g.fns.at(di(i)).self_ty = ty,
            d::CONST => g.consts.at(di(i)).self_ty = ty,
            _ => {}
        }
    }
    if new {
        x.next = HEAD | g.head(ty);
        link_impl(g, im);
    }
}
/// Enters trait impl `im` in the list of the trait and the outermost constructor of its `Self`, which `trait_impl` has
/// left in `next`. An impl for the opaque type of an alias is one for the type behind it, too: instances know only
/// that.
fn reveal_impls(g: &'static G) {
    let others = g.oimpls.lock().unwrap().clone();
    for i in others
        .into_iter()
        .map(|i| i as usize)
        .chain(g.base.timpls as usize..g.timpls.len())
    {
        let x = g.timpls[i];
        if !g.hasj(x.args) || x.neg || x.part {
            continue;
        }
        let old = glob::show(true);
        let a = guard(|| g.subst(x.args, &(0..t::params()).map(|i| t::PARAM0 + i).collect::<Vec<Ty>>()));
        glob::show(old);
        let a = a.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
        // Others are found as they are.
        let head = |a: &Ty| g.head(g.trargs(x.tr, a)[0]);
        if head(&a) == head(&x.args) {
            continue;
        }
        let id = g.timpls.push(TImpl { args: a, ..x });
        g.list_impl(x.tr, HEAD | g.head(g.trargs(x.tr, &a)[0]), id);
    }
}
fn link_impl(g: &'static G, im: &Impl) {
    let x = g.timpls.at(im.id as usize);
    // Nothing implements a trait unless something says so, but for auto traits.
    if im.neg && !g.is_auto(x.tr) || im.part {
        x.next = 0;
        return;
    }
    if im.neg {
        whole(g, x.args, x.np, im.ty_tok, &format!("!{}", g.name(g.traits[x.tr as usize].name)));
    }
    if x.tr == DROP {
        drop_impl(g, x.args, im.id, x.np, im);
    }
    if x.tr <= CLONE {
        hand_impl(g, x.tr, x.args, im);
    }
    if g.traits[x.tr as usize].lang == La::LEGACY as u8 + 1 {
        if let Some(d) = adt_no(g, x.args) {
            g.adts.at(d as usize).repr |= attr::RECV;
        }
    }
    if g.traits[x.tr as usize].lang == La::COERCE as u8 + 1 {
        if let Some(d) = adt_no(g, g.trargs(x.tr, &x.args)[0]) {
            g.adts.at(d as usize).repr |= attr::COERCE;
        }
    }
    g.list_impl(x.tr, x.next, im.id);
}
/// Fails if an impl of `tr` is for `ty` but not for all types of its kind. It may have more parameters, which its
/// bounds settle: `T: Trait<Assoc = U>`.
fn whole(g: &G, ty: Ty, np: u32, tk: u32, tr: &str) {
    if let (0, Tk::App(_, s, n)) = (mods(ty), g.tys[(ty & BASE) as usize]) {
        let l = g.tylist.slice(s as usize, n as usize);
        if n > np
            || l.iter()
                .enumerate()
                .any(|(i, t)| t.wrapping_sub(t::PARAM0) >= t::NPARAM || l[..i].contains(t))
        {
            fail(tk, format!("`{tr}` impls cannot be specialized"));
        }
    }
}
/// Fails if impl `im`, for all types of kind `a`, has bounds that the definition of `a` does not have.
fn same_bounds(g: &'static G, fx: &mut fx::Fx, a: &Adt, im: &TImpl) {
    if im.nb == 0 {
        return;
    }
    // From the parameters of the impl to those of the type.
    let mut to = vec![NONE; im.np as usize];
    if let Tk::App(_, s, n) = g.tys[im.args as usize] {
        for (i, t) in g.tylist.slice(s as usize, n as usize).iter().enumerate() {
            to[(t - t::PARAM0) as usize] = t::PARAM0 + i as u32;
        }
    }
    let l = g.bounds.slice(im.b0 as usize, im.nb as usize);
    // Those that the type does not have are what a bound says.
    while to.contains(&NONE) {
        let n = to.iter().filter(|t| **t == NONE).count();
        for b in l.iter().filter(|b| b.tr & BIND != 0 && b.tr < fx::OPQ) {
            let (x, t) = g.pair(b.args);
            let t = t.wrapping_sub(t::PARAM0) as usize;
            if t < to.len() && to[t] == NONE && !g.mentions(x, &|i| to[i as usize] == NONE) {
                to[t] = g.intern(Tk::Proj(b.tr & !BIND, g.subst(x, &to)));
            }
        }
        if n == to.iter().filter(|t| **t == NONE).count() {
            return;
        }
    }
    fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
    for b in l {
        let t = g.subst(b.args, &to);
        let t = fx.nz(t);
        fx.demand(b.tr, t, im.tok);
    }
}
/// A parameter that needs no size in type `a` needs none in the impl of `Drop` either.
fn same_sizes(g: &G, a: u32, im: &TImpl) {
    let Tk::App(_, s, n) = g.tys[(im.args & BASE) as usize] else {
        return;
    };
    if im.rlx == !0 || g.in_core(g.adts[a as usize].module) {
        return;
    }
    for (i, t) in g.tylist.slice(s as usize, n as usize).iter().enumerate() {
        let j = t.wrapping_sub(t::PARAM0);
        if j < 64 && im.rlx >> j & 1 == 0 && fx::relaxed(g, a, i as u32) {
            fail(
                im.tok,
                "`Drop` impl requires a size of a type parameter, but the type it is implemented for does not",
            );
        }
    }
}
/// Marks the names of core through which one gets at types that need drop: of these, and of fns and constants that have
/// such a type somewhere in their own. Methods of these types and of traits for them are not among them, as one must
/// have a value or the name first. Others that give one, as `to_vec` and the `to_owned` of `str`, which is called
/// without a look at that of the trait, are often names of other methods too: these get `gives`, and count when one is
/// called, see `Fx::leads`. A type with only a private pointer to one, as `Context` to a `Waker`, is not one: what its
/// methods return is what counts.
fn names_that_drop(g: &'static G) {
    fn within(g: &G, own: &[bool], items: &[bool], t: Ty) -> bool {
        if t == NONE {
            return false;
        }
        let t = if mods(t) != 0 { t & glob::BASE } else { t };
        if t < t::NPRIM {
            return false;
        }
        let any = |s: u32, n: u32| g.tylist.slice(s as usize, n as usize).iter().any(|t| within(g, own, items, *t));
        match g.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) => own[a as usize],
            Tk::App(a, s, n) => own[a as usize] || any(s, n),
            Tk::Tuple(s, n) => any(s, n),
            Tk::Proj(i, e) => items[i as usize] || within(g, own, items, e),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::Dyn(_, e, _) => {
                within(g, own, items, e)
            }
            _ => false,
        }
    }
    // Does a value of type `t` have a value of a parameter in it?
    fn carries(g: &G, carry: &[bool], t: Ty) -> bool {
        if t == NONE || mods(t) != 0 || t < t::NPRIM {
            return false;
        }
        match g.tys[t as usize] {
            Tk::App(a, s, n) => {
                carry[a as usize] && g.tylist.slice(s as usize, n as usize).iter().any(|t| carries(g, carry, *t))
            }
            Tk::Tuple(s, n) => g.tylist.slice(s as usize, n as usize).iter().any(|t| carries(g, carry, *t)),
            Tk::Array(e, _) | Tk::Slice(e) => carries(g, carry, e),
            Tk::Param(_) | Tk::Proj(..) | Tk::Dyn(..) => true,
            _ => false,
        }
    }
    let mut carry = vec![false; g.adts.len()];
    loop {
        let mut more = false;
        for i in 0..g.adts.len() {
            let a = &g.adts[i];
            if !carry[i]
                && a.state == 2
                && g.fields
                    .slice(a.f0 as usize, a.nf as usize)
                    .iter()
                    .any(|f| carries(g, &carry, f.ty))
            {
                carry[i] = true;
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    // Does one of type `t`, that of a private field, have one that needs drop in it, not only behind a pointer?
    fn keeps(g: &G, own: &[bool], carry: &[bool], items: &[bool], t: Ty) -> bool {
        if t == NONE || mods(t) != 0 || t < t::NPRIM {
            return false;
        }
        let any = |s: u32, n: u32| {
            g.tylist
                .slice(s as usize, n as usize)
                .iter()
                .any(|t| keeps(g, own, carry, items, *t))
        };
        match g.tys[t as usize] {
            Tk::Struct(a) | Tk::Enum(a) => own[a as usize],
            Tk::App(a, s, n) => own[a as usize] || carry[a as usize] && any(s, n),
            Tk::Tuple(s, n) => any(s, n),
            Tk::Array(e, _) | Tk::Slice(e) => keeps(g, own, carry, items, e),
            Tk::Proj(..) | Tk::Dyn(..) => within(g, own, items, t),
            _ => false,
        }
    }
    let (mut own, mut items) = (vec![false; g.adts.len()], vec![false; g.atys.len()]);
    for a in g.noisy.lock().unwrap().iter() {
        own[*a as usize] = true;
    }
    // The real std: all its crates at once.
    let std = g.all_of_std();
    if std {
        for i in 0..g.adts.len() {
            own[i] = g.adts[i].drop != 0;
        }
        for i in 0..g.atys.len() {
            items[i] = g.opaque(i as u32);
        }
    }
    if g.lang[La::BOX as usize] != 0 {
        own[g.lang[La::BOX as usize] as usize] = true;
    }
    loop {
        let mut more = false;
        for i in 0..g.adts.len() {
            let a = &g.adts[i];
            if !own[i]
                && a.state == 2
                && a.name != 0
                && g.fields.slice(a.f0 as usize, a.nf as usize).iter().any(|f| {
                    if g.open(f.vis & !glob::LEAK) {
                        within(g, &own, &items, f.ty)
                    } else {
                        keeps(g, &own, &carry, &items, f.ty)
                    }
                })
            {
                own[i] = true;
                more = true;
            }
        }
        for m in g.timpls.slice(0, g.timpls.len()) {
            let t = &g.traits[m.tr as usize];
            if m.neg || t.nt == 0 || g.trargs(m.tr, &m.args).iter().any(|t| within(g, &own, &items, *t)) {
                continue;
            }
            for (k, v) in g
                .iitems
                .slice((m.items + t.nf + t.nc) as usize, t.nt as usize)
                .iter()
                .enumerate()
            {
                let i = t.t0 as usize + k;
                if *v == 0 || items[i] || !within(g, &own, &items, *v - 1) {
                    continue;
                }
                // One that gives such values, as an iterator of them, is as if it had them: else each `next` would be a
                // fn that does.
                let me = g.trargs(m.tr, &m.args)[0];
                match g.tys[(me & glob::BASE) as usize] {
                    Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if std && mods(me) == 0 => {
                        more |= !own[a as usize];
                        own[a as usize] = true;
                    }
                    _ => {
                        items[i] = true;
                        more = true;
                    }
                }
            }
        }
        if !more {
            break;
        }
    }
    let show = std::env::var("DERUST_DROPS").is_ok();
    let mark = |n: u32, what: &str, bit: u8| {
        if show {
            eprintln!("{what} {}", g.name(n));
        }
        g.mark(n, bit);
    };
    for i in 0..g.adts.len() {
        if own[i] && g.open(g.adts[i].vis & !glob::LEAK) && !g.modules[g.adts[i].module as usize].block {
            mark(g.adts[i].name, "type", glob::DROPS);
        }
    }
    // Nobody gets at one that core keeps to itself; and those have plain names, as `T` or `text`.
    let hidden = |m: u32, n: u32| {
        let e = g.names.get(m, n);
        e.val != 0 && !g.open(e.vvis)
    };
    for i in 0..g.consts.len() {
        let c = &g.consts[i];
        if within(g, &own, &items, c.ty) && !(c.self_ty == NONE && hidden(c.module, c.name)) {
            mark(g.consts[i].name, "const", glob::DROPS);
        }
    }
    for i in 0..g.fns.len() {
        let f = &g.fns[i];
        if within(g, &own, &items, f.self_ty) || g.modules[f.module as usize].block {
            continue;
        }
        let of = f.tr != 0 || f.self_ty != NONE;
        // One that takes such a value may be how the type of `x.into()` is known.
        if within(g, &own, &items, f.ret)
            || g.tylist
                .slice(f.params as usize, f.nparams as usize)
                .iter()
                .any(|t| keeps(g, &own, &carry, &items, *t))
        {
            if show && of {
                eprintln!("method {}", g.name(f.name));
            }
            g.fns.at(i).gives = true;
            if !of && !hidden(f.module, f.name) {
                mark(f.name, "fn", glob::DROPS);
            }
        }
    }
    // The macros that make one, what drops any type, also `dyn`, and the trait whose associated type may be one without
    // a call of its methods. Those that core got when it was made.
    if std {
        for s in 0..g.syms.count() {
            g.unmark(s as u32, glob::DROPS);
        }
        g.inner_last();
    }
    let more = ["vec", "format", "drop_in_place", "ToOwned"].map(|n| g.syms.find(n));
    for n in more.into_iter().flatten() {
        mark(n, "", glob::DROPS);
    }
    if !std {
        return;
    }
    // In std these are many, as `read`, `Entry` and `Error`. But for most of them one has to name a module that has
    // them too. So here are the names of these modules.
    let leads = |x: Def, vis: u32| {
        x != 0
            && g.open(vis)
            && match dk(x) {
                d::TYPE => within(g, &own, &items, di(x) as u32),
                d::ALIAS => within(g, &own, &items, g.aliases[di(x)].ty),
                d::FN => g.fns[di(x)].gives,
                d::CONST => within(g, &own, &items, g.consts[di(x)].ty),
                _ => false,
            }
    };
    let (mut l, mut called, mut open) = (vec![], vec![vec![]; g.modules.len()], vec![false; g.modules.len()]);
    // From the roots, and what the prelude has, one gets everywhere.
    for c in g.crates.iter() {
        if matches!(c.name.as_str(), "core" | "alloc" | "std") {
            open[c.root as usize] = true;
        }
    }
    for m in g.prels.iter().chain(g.prelc.iter()) {
        if *m != NONE {
            open[*m as usize] = true;
        }
    }
    let n = g.syms.count() as u32;
    g.names.each(|e| {
        let (m, s) = ((e.key >> 32) as u32, e.key as u32 - 1);
        if s >= n || m as usize >= g.modules.len() {
            return;
        }
        if dk(e.ty) == d::MOD && g.open(e.tvis) && !g.crates.iter().any(|c| c.root as usize == di(e.ty)) {
            called[di(e.ty)].push(s);
        }
        if leads(e.ty, e.tvis) || leads(e.val, e.vvis) {
            l.push((s, m));
        }
    });
    // Who has all that a module has.
    let mut ups = vec![vec![]; g.modules.len()];
    for m in 0..g.modules.len() {
        let mut x = g.modules[m].globs;
        while x != 0 {
            let y = g.globs[x as usize - 1];
            if dk(y.target) == d::MOD {
                ups[di(y.target)].push(m);
            }
            x = y.next;
        }
    }
    let mut out: Vec<(u32, u32)> = vec![];
    let mut always: Vec<u32> = more.into_iter().flatten().collect();
    for (s, m) in l {
        let mut all = vec![m as usize];
        let mut i = 0;
        while i < all.len() {
            for u in &ups[all[i]] {
                if !all.contains(u) {
                    all.push(*u);
                }
            }
            i += 1;
        }
        let anywhere = all.iter().any(|m| open[*m]);
        if anywhere {
            always.push(s);
        }
        // Else it is in no module that others can name.
        if anywhere || all.iter().any(|m| !called[*m].is_empty()) {
            g.mark(s, glob::DROPS);
        }
        for m in all {
            out.extend(called[m].iter().map(|c| (s, *c)));
        }
    }
    always.sort_unstable();
    out.sort_unstable();
    out.dedup();
    out.retain(|x| always.binary_search(&x.0).is_err());
    if show {
        for x in &out {
            eprintln!("{} in {}", g.name(x.0), g.name(x.1));
        }
        for s in &always {
            eprintln!("always {}", g.name(*s));
        }
    }
    g.old.get_mut().leads = out;
}
/// The preludes of the real std are globs of globs, and each name that a program does not define goes through them:
/// puts all they have into themselves.
fn flat_preludes(g: &'static G) {
    let n = g.modules.len();
    for p in *g.prels {
        let mut from = vec![p];
        let mut i = 0;
        while i < from.len() {
            let mut x = g.modules[from[i] as usize].globs;
            while x != 0 {
                let y = g.globs[x as usize - 1];
                if dk(y.target) == d::MOD {
                    let m = di(y.target) as u32;
                    if !from.contains(&m) {
                        from.push(m);
                    }
                } else {
                    return;
                }
                x = y.next;
            }
            i += 1;
        }
        let mut l = vec![];
        g.names.each(|e| {
            let m = (e.key >> 32) as u32;
            if (m as usize) < n && from[1..].contains(&m) {
                l.push(e.key as u32 - 1);
            }
        });
        l.sort_unstable();
        l.dedup();
        g.names.get_mut().reserve(l.len());
        for s in l {
            for ns in 0..2 {
                let x = g.lookup(p, s, ns);
                if x != 0 {
                    g.names.set(p, s, ns, x);
                }
            }
        }
        g.modules.at(p as usize).globs = 0;
    }
}
/// Notes in the definition of `ty` that impl `id` is its `Drop`. That must be for all types of the kind.
fn drop_impl(g: &'static G, ty: Ty, id: u32, np: u32, im: &Impl) {
    let a = match if mods(ty) == 0 { g.tys[ty as usize] } else { Tk::Prim } {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => a,
        _ => fail(im.ty_tok, "the `Drop` trait may only be implemented for local structs and enums"),
    };
    let x = g.adts.at(a as usize);
    whole(g, ty, np, im.ty_tok, "Drop");
    if x.derive >> COPY & 1 != 0 {
        fail(attr::name_at(g, x), "the trait `Copy` cannot be implemented for a type with a destructor");
    }
    x.drop = id + 1;
    *g.dr.get_mut() = true;
    *g.mayd.get_mut() = true;
    if g.core.0 == *g.root {
        g.noisy.lock().unwrap().push(a);
    }
}
/// Notes in the definition of `ty` that impl `im` is that of `tr`, `Copy` or `Clone`.
fn hand_impl(g: &'static G, tr: u32, ty: Ty, im: &Impl) {
    // Core has impls for what is `Copy` by itself; they say the same.
    if g.in_core(im.module)
        && (mods(ty) != 0 || !matches!(g.tys[ty as usize], Tk::Struct(_) | Tk::Enum(_) | Tk::App(..)))
    {
        return;
    }
    let name = g.name(g.traits[tr as usize].name);
    let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..), 0) = (g.tys[(ty & BASE) as usize], mods(ty)) else {
        fail(im.ty_tok, format!("the trait `{name}` may only be implemented for structs and enums"))
    };
    let a = g.adts.at(a as usize);
    if a.derive >> tr & 1 != 0 && !g.odd_arg(ty) {
        fail(
            im.ty_tok,
            format!("conflicting implementations of trait `{name}` for type `{}`: it is derived too", g.tyname(ty)),
        );
    }
    a.derive |= 1 << (HAND + tr);
    *g.hc.get_mut() = true;
}
/// What is `Copy` must be `Clone`, have no `drop`, and only fields that are `Copy`. For what is derived, only the first
/// is checked here.
fn copies(g: &'static G, fx: &mut fx::Fx) {
    for i in g.base.adts as usize..g.adts.len() {
        let a = &g.adts[i];
        if a.derive & 3 == 1 << CLONE && a.repr & attr::PACKED != 0 {
            fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
            fx.assume_all(&(0..a.np).map(|i| Bound { tr: COPY, args: t::PARAM0 + i }).collect::<Vec<_>>());
            attr::each_field(g, a, false, |f| {
                let t = fx.nz(f.ty);
                fx.demand(COPY, t, a.tok - 1);
            });
        }
        if a.derive & 3 != 1 << COPY {
            continue;
        }
        let l: Vec<Ty> = (0..a.np).map(|i| t::PARAM0 + i).collect();
        fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
        fx.assume_all(&l.iter().map(|t| Bound { tr: COPY, args: *t }).collect::<Vec<_>>());
        fx.demand(CLONE, if a.np == 0 { a.ty } else { g.intern_app(i as u32, &l) }, a.tok - 1);
    }
    for i in g.base.timpls as usize..g.timpls.len() {
        let im = g.timpls[i];
        if im.tr != COPY || im.neg {
            continue;
        }
        let Some(a) = (if mods(im.args) == 0 { g.adt(im.args) } else { None }) else {
            continue;
        };
        if a.drop != 0 {
            fail(im.tok, "the trait `Copy` cannot be implemented for a type with a destructor");
        }
        let l = if let Tk::App(_, s, n) = g.tys[im.args as usize] {
            g.tylist.slice(s as usize, n as usize)
        } else {
            &[]
        };
        fx.enter_wf(im.b0, im.nb, None, im.tok);
        for f in g.fields.slice(a.f0 as usize, a.nf as usize) {
            let t = fx.nz(g.subst(f.ty, l));
            if fx.builtin(COPY, t) != 2 {
                fail(
                    im.tok,
                    format!(
                        "the trait `Copy` cannot be implemented for this type: a field is `{}`, which is not `Copy`",
                        g.tyname(t)
                    ),
                );
            }
        }
    }
}
/// The fields of unions are what needs no drop as one can see: `Copy`, `ManuallyDrop`, references, or tuples and arrays
/// of these.
#[cold]
fn unions(g: &'static G, fx: &mut fx::Fx) {
    fn fits(g: &G, fx: &mut fx::Fx, t: Ty) -> bool {
        if mods(t) != 0 {
            return true;
        }
        match g.tys[t as usize] {
            Tk::Tuple(a, n) => (a..a + n).all(|i| fits(g, fx, g.tylist[i as usize])),
            Tk::Array(e, _) => fits(g, fx, e),
            Tk::App(a, ..) if a == g.lang[La::MANUALLY as usize] => true,
            _ => fx.builtin(COPY, t) == 2,
        }
    }
    for i in g.base.adts as usize..g.adts.len() {
        let a = &g.adts[i];
        if a.repr & attr::UNION == 0 {
            continue;
        }
        if a.nf == 0 {
            fail(a.tok - 1, "unions cannot have zero fields");
        }
        fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
        attr::each_field(g, a, false, |f| {
            let t = fx.nz(f.ty);
            if !fits(g, fx, t) {
                fail(
                    a.tok - 1,
                    format!(
                        "the field `{}` of a union must implement `Copy` or be wrapped in `ManuallyDrop<...>`",
                        g.name(f.name)
                    ),
                );
            }
        });
        // What `derive(Clone)` makes for a union is a copy.
        if a.derive & 3 == 1 << CLONE {
            let l: Vec<Ty> = (0..a.np).map(|i| t::PARAM0 + i).collect();
            fx.assume_all(&l.iter().map(|t| Bound { tr: CLONE, args: *t }).collect::<Vec<_>>());
            fx.demand(
                COPY,
                if a.np == 0 { a.ty } else { g.intern_app(i as u32, &l) },
                attr::derive_at(g, attr::name_at(g, a), lex::s::CLONE),
            );
        }
    }
}
/// Where `Copy` or `Clone` is derived, all fields must have it if the parameters do.
fn copy_fields(g: &'static G, fx: &mut fx::Fx) {
    // Most fields, without `Fx`: they derive what is asked for themselves.
    let easy = |t: Ty, d: u8| {
        if mods(t) != 0 {
            g.deref(t).0 != MUTREF
        } else {
            t < t::NPRIM
                || matches!(g.tys[t as usize], Tk::Struct(a) | Tk::Enum(a)
                    if g.adts[a as usize].derive & (d | 3 << HAND) == d)
        }
    };
    for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
        let d = a.derive & 3;
        if d == 0 {
            continue;
        }
        let fs = g.fields.slice(a.f0 as usize, a.nf as usize);
        if fs.iter().all(|f| easy(f.ty, d)) {
            continue;
        }
        for tr in [CLONE, COPY] {
            // What a union does is said in `unions`.
            if a.derive >> tr & 1 == 0 || tr == CLONE && a.repr & attr::UNION != 0 {
                continue;
            }
            fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
            // As in `derived_bounds`.
            let mut l: Vec<_> = (0..a.np).map(|i| Bound { tr, args: t::PARAM0 + i }).collect();
            for (k, f) in fs.iter().enumerate().filter(|_| a.np != 0) {
                let mut told = None;
                projs(g, f.ty, &mut |t| {
                    if *told.get_or_insert_with(|| attr::names_types_of(g, a, k as u32)) {
                        l.push(Bound { tr, args: t });
                    }
                });
            }
            fx.assume_all(&l);
            attr::each_field(g, a, false, |f| {
                if easy(f.ty, d) {
                    return;
                }
                let t = fx.nz(f.ty);
                if fx.builtin(tr, t) != 2 {
                    fail(
                        a.tok - 1,
                        if tr == CLONE {
                            format!("the trait bound `{}: Clone` is not satisfied", g.tyname(t))
                        } else {
                            format!(
                                "the trait `Copy` cannot be implemented for this type: a field is `{}`, which is \
                                not `Copy`",
                                g.tyname(t)
                            )
                        },
                    );
                }
            });
        }
    }
}
/// Each lifetime of a type must occur in it.
fn occur_lifetimes(g: &G) {
    use lex::k;
    for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
        if a.lt == 0 || !g.mine(a.tok) {
            continue;
        }
        let head = a.lt..g.skip_angles(a.lt);
        let mut open = head.end;
        while !matches!(g.tok(open) & 63, k::LC | k::LP | k::SEMI) {
            open += if g.tok(open) == lex::kw(lex::s::WHERE) {
                // Before a body in braces or, of a struct with none, before the `;`.
                bounds_length(g, open)
            } else {
                1
            };
        }
        let end = if g.tok(open) & 63 == k::SEMI {
            open
        } else {
            open + (g.tok(open) >> 6)
        };
        // The `where` of a tuple struct is behind its fields.
        let behind = if g.tok(open) & 63 == k::LP && g.tok(end + 1) == lex::kw(lex::s::WHERE) {
            end + 1..end + 1 + bounds_length(g, end + 1)
        } else {
            0..0
        };
        let mut first = true;
        for q in head.start + 1..head.end {
            let t = g.tok(q);
            if t & 63 == k::LIFE && first {
                let in_body = (open..end).any(|p| g.tok(p) == t || g.tok(p) & 63 == k::MACID);
                // One that is not declared is told instead, by life.rs.
                let other = || {
                    (open..end).any(|p| {
                        g.tok(p) & 63 == k::LIFE
                            && !matches!(g.tok(p) >> 6, lex::s::STATIC | lex::s::UNDERSCORE)
                            && !(a.lt..open).any(|q| g.tok(q) == g.tok(p))
                    }) && !(open..end).any(|p| g.tok(p) == lex::kw(lex::s::FOR))
                };
                let projects = (open..end).any(|p| g.tok(p) == k::PATH);
                if !in_body
                    && !told_by_bounds(g, t, q + 1..open, projects)
                    && !told_by_bounds(g, t, behind.clone(), projects)
                    && !other()
                {
                    fail(q, format!("lifetime parameter `'{}` is never used", g.name(t >> 6)));
                }
            }
            first = t == k::COMMA || t & 63 == k::RB;
        }
    }
}
/// How many tokens the `where` at `from` has, up to the `{` of a body or the `;`.
fn bounds_length(g: &G, from: u32) -> u32 {
    use lex::k;
    let mut q = from + 1;
    while !matches!(g.tok(q) & 63, k::LC | k::SEMI | k::EOF) {
        if matches!(g.tok(q) & 63, k::LP | k::LB) {
            q += g.tok(q) >> 6;
        }
        q += 1;
    }
    q - from
}
/// Do the bounds in `at` tell the lifetime `life` of a type, which is not in its fields? What an associated type is to
/// be does, as in `T: Tr<Item = &'a u8>` and `F: Fn() -> &'a u8`. If a field `projects`, being of type `T::Item`, any
/// argument of a trait does: `T: Tr<'a>`.
fn told_by_bounds(g: &G, life: u32, at: std::ops::Range<u32>, projects: bool) -> bool {
    use lex::k;
    if projects {
        return at
            .into_iter()
            .any(|p| g.tok(p) == life && !matches!(g.tok(p - 1), k::COLON | k::PLUS) && g.tok(p + 1) != k::COLON);
    }
    at.clone()
        .filter(|p| matches!(g.tok(*p), k::EQ | k::ARROW))
        .any(|p| (p + 1..type_end(g, p + 1, at.end)).any(|q| g.tok(q) == life))
}
/// Where the type at `q` ends, before `end` at the latest: at a `,`, a `+` or a `>` that is not its own.
fn type_end(g: &G, mut q: u32, end: u32) -> u32 {
    use lex::k;
    let mut depth = 0;
    while q < end {
        let t = g.tok(q);
        match t & 63 {
            k::LT => depth += 1,
            k::SHL => depth += 2,
            k::GT => depth -= 1,
            k::SHR => depth -= 2,
            k::COMMA | k::PLUS if depth == 0 => return q,
            k::LP | k::LB | k::LC => q += t >> 6,
            _ => {}
        }
        if depth < 0 {
            return q;
        }
        q += 1;
    }
    end
}
/// Each type parameter of a type must occur in it, and not only as an argument for one that does not.
fn occur(g: &G) {
    let b = g.base.adts as usize;
    if (b..g.adts.len()).all(|i| g.adts[i].np == 0) {
        return;
    }
    let mut seen = vec![0u64; g.adts.len() - b];
    if let Some(x) = seen.get_mut((g.lang[La::PHANTOM as usize] as usize).wrapping_sub(b)) {
        *x = !0;
    }
    // What is behind something invariant, a projection or an object counts as used, whatever becomes of it there.
    fn of(g: &G, seen: &[u64], t: Ty, inv: bool) -> u64 {
        if t & BASE < t::NPRIM || !g.hasv(t) {
            return 0;
        }
        let inv = inv || {
            let mut m = mods(t);
            while m != 0 && m & 7 != MUTREF && m & 7 != CPTR + 1 {
                m >>= 3;
            }
            m != 0
        };
        let all = |a: u32, n: u32, inv| {
            g.tylist
                .slice(a as usize, n as usize)
                .iter()
                .fold(0, |m, t| m | of(g, seen, *t, inv))
        };
        match g.tys[(t & BASE) as usize] {
            Tk::Param(i) => 1 << i,
            Tk::App(d, a, n) if d >= g.base.adts && !inv => (0..n)
                .filter(|i| seen[(d - g.base.adts) as usize] >> i & 1 != 0)
                .fold(0, |m, i| m | of(g, seen, g.tylist[(a + i) as usize], false)),
            Tk::App(_, a, n) | Tk::Tuple(a, n) => all(a, n, inv),
            Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) | Tk::FnDef(_, e) => of(g, seen, e, inv),
            Tk::Proj(_, e) | Tk::Dyn(_, e, _) => of(g, seen, e, true),
            _ => 0,
        }
    }
    loop {
        let mut more = false;
        for i in b..g.adts.len() {
            let a = &g.adts[i];
            if a.np != 0 {
                let m = g
                    .fields
                    .slice(a.f0 as usize, a.nf as usize)
                    .iter()
                    .fold(seen[i - b], |m, f| m | of(g, &seen, f.ty, false));
                more |= m != seen[i - b];
                seen[i - b] = m;
            }
        }
        if !more {
            break;
        }
    }
    for i in b..g.adts.len() {
        let a = &g.adts[i];
        if a.np == 0 || seen[i - b].count_ones() >= a.np {
            continue;
        }
        // `F: Fn() -> T` says what `T` is, if there is an `F`.
        let any = vec![!0; seen.len()];
        for _ in 0..a.nb {
            for x in g.bounds.slice(a.b0 as usize, a.nb as usize) {
                if x.tr & BIND != 0 {
                    let (k, v) = g.pair(x.args);
                    if of(g, &any, k, false) & !seen[i - b] == 0 {
                        seen[i - b] |= of(g, &any, v, false);
                    }
                }
            }
        }
        let mut n = 0;
        g.generics(a.gt, |sym, q| {
            if seen[i - b] >> n & 1 == 0 && g.tok(q - 1) != lex::kw(lex::s::CONST) {
                fail(q, format!("type parameter `{}` is never used", g.name(sym)));
            }
            n += 1;
        });
    }
}
/// Generic types must not hold themselves; for others that shows when they are laid out.
fn finite(g: &G) {
    let b = g.base.adts as usize;
    if (b..g.adts.len()).all(|i| g.adts[i].np == 0) {
        return;
    }
    // Parameters of which values are held in place.
    struct S<'a> {
        g: &'a G,
        held: Vec<u64>,
        state: Vec<u8>,
    }
    impl S<'_> {
        fn ty(&mut self, t: Ty) -> u64 {
            if mods(t) != 0 {
                return 0;
            }
            let g = self.g;
            match g.tys[t as usize] {
                Tk::Param(i) => 1 << i,
                Tk::Array(e, _) => self.ty(e),
                Tk::Tuple(a, n) => g.tylist.slice(a as usize, n as usize).iter().fold(0, |m, t| m | self.ty(*t)),
                Tk::Struct(a) | Tk::Enum(a) => {
                    self.adt(a);
                    0
                }
                Tk::App(d, a, n) => {
                    self.adt(d);
                    (0..n)
                        .filter(|i| self.held[d as usize] >> i & 1 != 0)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .fold(0, |m, i| m | self.ty(g.tylist[(a + i) as usize]))
                }
                // `struct S<A: Tr>(A::Out<Self>)`: only an instance tells. Each body asks for these if there may be
                // something to drop.
                Tk::Proj(_, a) => {
                    if self.around(a) {
                        *g.mayd.get_mut() = true;
                    }
                    0
                }
                _ => 0,
            }
        }
        /// Is a type that is being looked at one of those in `t`?
        fn around(&self, t: Ty) -> bool {
            let any = |a: u32, n: u32| self.g.tylist.slice(a as usize, n as usize).iter().any(|t| self.around(*t));
            if mods(t) != 0 || t < t::NPRIM {
                return false;
            }
            match self.g.tys[t as usize] {
                Tk::App(d, a, n) => self.state[d as usize] == 1 || any(a, n),
                Tk::Tuple(a, n) => any(a, n),
                Tk::Array(e, _) | Tk::Proj(_, e) => self.around(e),
                _ => false,
            }
        }
        fn adt(&mut self, d: u32) {
            let (g, i) = (self.g, d as usize);
            let a = &g.adts[i];
            if self.state[i] == 2 {
                return;
            }
            if self.state[i] == 1 {
                fail(attr::head_of(g, a.tok - 1), format!("recursive type `{}` has infinite size", g.name(a.name)));
            }
            self.state[i] = 1;
            if a.state != 2 {
                ceval::fields(g, d);
            }
            let m = g
                .fields
                .slice(a.f0 as usize, a.nf as usize)
                .iter()
                .fold(0, |m, f| m | self.ty(f.ty));
            (self.held[i], self.state[i]) = (m, 2);
        }
    }
    let mut s = S { g, held: vec![0; g.adts.len()], state: vec![0; g.adts.len()] };
    for i in b..g.adts.len() {
        if g.adts[i].np != 0 {
            s.adt(i as u32);
        }
    }
}
/// The bounds of an impl of `Drop` must follow from those of the type.
fn drop_bounds(g: &'static G, fx: &mut fx::Fx) {
    for i in g.base.adts as usize..g.adts.len() {
        let a = &g.adts[i];
        if a.derive >> COPY & 1 != 0
            && g.nd(if a.np == 0 {
                a.ty
            } else {
                g.intern_app(i as u32, &(0..a.np).map(|i| t::PARAM0 + i).collect::<Vec<Ty>>())
            }) == 2
        {
            fail(a.tok, "the trait `Copy` cannot be implemented for this type: a field needs drop");
        }
        if a.drop != 0 {
            let im = &g.timpls[a.drop as usize - 1];
            same_bounds(g, fx, a, im);
            same_sizes(g, i as u32, im);
        }
    }
}
/// Impls of `CoerceUnsized` and `DispatchFromDyn` say that a struct can become another of its kind: one of its fields
/// does, which must be able to.
fn coercions(g: &'static G, fx: &mut fx::Fx) {
    for i in g.base.timpls as usize..g.timpls.len() {
        let im = &g.timpls[i];
        let l = g.traits[im.tr as usize].lang;
        let disp = l == La::DISPATCH as u8 + 1;
        if !disp && l != La::COERCE as u8 + 1 || im.neg {
            continue;
        }
        let name = if disp { "DispatchFromDyn" } else { "CoerceUnsized" };
        let (from, to) = g.pair(im.args);
        if mods(from) != 0 && g.core.0 == *g.root {
            continue;
        } // those of pointers are in core
        let of = |t: Ty| adt_no(g, t).filter(|a| g.adts[*a as usize].kind != 3);
        let a = match (of(from), of(to)) {
            (Some(a), Some(b)) if a == b => &g.adts[a as usize],
            _ => fail(im.tok, format!("the trait `{name}` may only be implemented for a coercion between structures")),
        };
        if disp && a.repr & (attr::C | attr::PACKED) != 0 {
            fail(im.tok, "structs implementing `DispatchFromDyn` may not have `#[repr(packed)]` or `#[repr(C)]`");
        }
        let args = |t: Ty| match g.tys[t as usize] {
            Tk::App(_, s, n) => g.tylist.slice(s as usize, n as usize),
            _ => &[],
        };
        let mut new = vec![];
        for f in g.fields.slice(a.fields as usize, a.nfields as usize) {
            let (x, y) = (fx.nz(g.subst(f.ty, args(from))), fx.nz(g.subst(f.ty, args(to))));
            if adt_no(g, x) == Some(g.lang[La::PHANTOM as usize]) {
                continue;
            }
            if x != y {
                new.push((x, y));
            } else if disp && (x & LOCAL != 0 || g.layout(x).size != 0 || g.layout(x).lg != 0) {
                fail(
                    im.tok,
                    format!(
                        "the trait `DispatchFromDyn` does not allow a field like `{}`, of type `{}`, besides the \
                        one being coerced: only one without size, alignment or type parameters",
                        g.name(f.name),
                        g.tyname(x)
                    ),
                );
            }
        }
        let [(x, y)] = new[..] else {
            fail(
                im.tok,
                format!(
                    "implementing `{name}` requires {} field to be coerced",
                    if new.is_empty() { "a" } else { "only one" }
                ),
            )
        };
        fx.enter_wf(im.b0, im.nb, None, im.tok - 1);
        fx.demand(im.tr, g.intern_tuple(&[x, y]), im.tok);
    }
}
/// Is there a `=` before the `;` that ends the const whose `:` is at `q`?
fn has_init(g: &G, mut q: u32) -> bool {
    loop {
        match g.tok(q) & 63 {
            lex::k::EQ | lex::k::GE | lex::k::SHREQ => return true,
            lex::k::SEMI => return false,
            lex::k::LP | lex::k::LB => q += g.tok(q) >> 6,
            _ => {}
        }
        q += 1;
    }
}
/// Reads the associated types of impl `id`, once all impls are entered.
fn impl_types(g: &'static G, fx: &mut fx::Fx, im: &Impl, id: usize) {
    if !g.items(im).iter().any(|x| dk(x.1) == d::ATYPE) {
        return;
    }
    let ti = g.timpls[id];
    fx.reset();
    (fx.module, fx.self_ty) = (im.module, g.trargs(ti.tr, &ti.args)[0]);
    if im.gt != 0 {
        fx.generics(im.gt, 0, false);
    }
    fx.enter_impl(im, ti.tr, ti.args);
    for &(n, x, _) in g.items(im) {
        if dk(x) != d::ATYPE {
            continue;
        }
        fx.p = di(x) as u32;
        let it = di(g.names.get(TROWN | ti.tr, n).ty) as u32;
        fx.same_lifetimes(it);
        let plain = g.tok(fx.p) == lex::k::EQ && g.atys[it as usize].np == 0;
        if plain {
            fx.p += 1;
        } else {
            fx.gat_value(im, id as u32, it);
        }
        (fx.impls, fx.al) = (
            if fx.has_feat(mac::ITIAT) || inside() {
                fx::opaque::RET | fx::opaque::ALI
            } else {
                0
            },
            fx::opaque::ALIAS + 1 + id as u32,
        );
        let ty = fx.ty_unsized();
        fx.impls = 0;
        g.check_area(ti.tr, ti.args, ty, fx.p - 1);
        if ty & LOCAL == 0
            && g.lacking(ty)
            && !g.atys[it as usize].rlx
            && !fx.granted(g.lang[glob::La::TSIZED as usize], ty)
        {
            fail(fx.p - 1, format!("the size of `{}` is not known, as an associated type must be", g.tyname(ty)));
        }
        let own = if plain {
            None
        } else {
            g.wheres
                .lock()
                .unwrap()
                .last()
                .filter(|w| (w.0, w.1) == (id as u32, it) && w.3 != 0)
                .map(|w| (w.3, w.2.clone()))
        };
        if ti.rlx != 0 && ti.rlx != !0 || own.is_some() {
            let (r, l) = own.unwrap_or_default();
            fx.open_value(&ti, it, ty, r, &l);
        }
        if plain && g.tok(fx.p) == lex::kw(lex::s::WHERE) {
            fx.p = di(x) as u32;
            fx.gat_value(im, id as u32, it);
            fx.ty_unsized();
        } else if g.tok(fx.p) != lex::k::SEMI && plain {
            fail(fx.p, "expected `;`");
        }
        if g.atys[it as usize].np != 0 {
            fx.generics(im.gt, 0, false);
            fx.gat = 0;
        }
        g.iitems
            .set((ti.items + g.iitem(g.names.get(TROWN | ti.tr, n).ty, ti.tr)) as usize, ty + 1);
    }
}
/// Rejects items of traits that need `Self` to be `Sized` where it may not be; for bodies see `Fx::check_unsized`.
fn self_by_value(g: &G) {
    for i in g.base.traits as usize..g.traits.len() {
        let t = g.traits[i];
        if t.nt != 0 && !inside() {
            fx::gat::lent_by_self(g, i);
        }
        if g.self_sized(i as u32) || g.in_core(t.module) {
            continue;
        }
        let no = |tk| fail(tk, "the size for values of type `Self` cannot be known: `Self: Sized` is needed");
        for b in g.bounds.slice(t.b0 as usize, t.nb as usize) {
            if b.tr & BIND == 0
                && g.trargs(b.tr, &b.args)[1..].iter().enumerate().any(|(i, t)| {
                    g.holds_self(*t, true)
                        && !(*t == t::PARAM0 && {
                            let x = &g.traits[b.tr as usize];
                            let mut wh = x.tok;
                            while !matches!(g.tok(wh), lex::k::LC | lex::k::SEMI | lex::k::EOF)
                                && g.tok(wh) & 63 != lex::k::LC
                                && g.tok(wh) != lex::kw(lex::s::WHERE)
                            {
                                wh += 1;
                            }
                            fx::relaxed_in(g, x.gt, if g.tok(wh) == lex::kw(lex::s::WHERE) { wh } else { 0 }, i as u32)
                        })
                })
            {
                no(t.tok - 1);
            }
        }
        for f in g.fns.slice(t.f0 as usize, t.nf as usize) {
            if !f.sized
                && g.tylist
                    .slice(f.params as usize, f.nparams as usize)
                    .iter()
                    .chain([&f.ret])
                    .any(|t| g.holds_self(*t, f.body != 0))
            {
                no(f.sig);
            }
        }
    }
}
/// Rejects impls of one trait that could apply to the same type.
impl G {
    /// Of the head of the impl whose type is at `tok`: 1 there are lifetimes in what it is for, 2 `'static` is
    /// anywhere, 4 a type parameter is bounded by one.
    fn head_lifes(&self, tok: u32) -> u8 {
        let life = |q: u32| self.tok(q) & 63 == lex::k::LIFE;
        let mut p = tok;
        while p > 0 && self.tok(p) != lex::kw(lex::s::IMPL) {
            p -= 1;
        }
        let (mut r, mut param) = (0, false);
        while !matches!(self.tok(p) & 63, lex::k::LC | lex::k::SEMI | lex::k::EOF) {
            if self.tok(p) == lex::k::COLON {
                param = !life(p - 1);
            }
            if matches!(self.tok(p), lex::k::COMMA | lex::k::LT) {
                param = false;
            }
            if life(p) {
                r |= (p >= tok) as u8
                    | ((self.tok(p) >> 6 == lex::s::STATIC) as u8) << 1
                    | ((param && matches!(self.tok(p - 1), lex::k::COLON | lex::k::PLUS)) as u8) << 2;
            }
            p += 1;
        }
        r
    }
    /// Is the impl whose type is at `tok` for something called with a reference of any lifetime, as `&dyn Fn(&A)`?
    #[cold]
    fn takes_any_life(&self, tok: u32) -> bool {
        use lex::k;
        let mut p = tok;
        while !matches!(self.tok(p) & 63, k::LC | k::SEMI | k::EOF) && self.tok(p) != lex::kw(lex::s::WHERE) {
            let called = self.tok(p) == lex::kw(lex::s::FN)
                || self.tok(p) & 63 == k::IDENT && matches!(self.name(self.tok(p) >> 6), "Fn" | "FnMut" | "FnOnce");
            if called && self.tok(p + 1) & 63 == k::LP {
                return (p + 2..p + 1 + (self.tok(p + 1) >> 6))
                    .any(|q| matches!(self.tok(q), k::AND | k::ANDAND) && self.tok(q + 1) & 63 != k::LIFE);
            }
            p += 1;
        }
        false
    }
}
/// `Fx::denied`, by impls that ask for no lifetime: whether `impl<'a, T: 'a> !Tr for &'a T` is for all `&T` is not
/// known.
#[cold]
fn denied_for_all(g: &'static G, fx: &mut fx::Fx, a: &TImpl, b: &TImpl) -> bool {
    fx.denied(a, b)
        && !(g.base.timpls as usize..g.timpls.len()).any(|i| g.timpls[i].neg && g.head_lifes(g.timpls[i].tok) & 4 != 0)
}
fn overlaps(g: &'static G, fx: &mut fx::Fx) {
    let head = |x: &TImpl| g.head(g.trargs(x.tr, &x.args)[0]);
    let spec = g.feat(mac::SPECIAL);
    let mut specs = vec![];
    let test = |fx: &mut fx::Fx, specs: &mut Vec<(usize, usize)>, i: usize, j: usize| {
        let (a, b) = (g.timpls[i], g.timpls[j]);
        if fx.conflict(&a, &b) {
            if g.traits[a.tr as usize].spec & 4 != 0 && !a.neg && !b.neg {
                // The same but for lifetimes: which one is meant cannot be told. Nor by us which ones differ.
                if a.args == b.args && a.nb == 0 && b.nb == 0 && g.head_lifes(a.tok) & g.head_lifes(b.tok) & 1 != 0 {
                    fail(
                        a.tok.min(b.tok),
                        format!(
                            "type annotations needed: cannot satisfy `{}: {}`",
                            g.tyname(g.trargs(a.tr, &a.args)[0]),
                            g.name(g.traits[a.tr as usize].name)
                        ),
                    );
                }
                return;
            }
            if spec && a.neg == b.neg {
                let (x, y) = (fx.specializes(&a, &b), fx.specializes(&b, &a));
                let old = |i| i < g.base.timpls as usize; // all of core's are taken for const
                if x != y {
                    if x {
                        g.no_circle(&a, &b);
                    } else {
                        g.no_circle(&b, &a);
                    }
                }
                if x != y
                    && (if x {
                        a.konst || !b.konst || old(j)
                    } else {
                        b.konst || !a.konst || old(i)
                    })
                {
                    specs.push(if x { (i, j) } else { (j, i) });
                    return;
                }
            }
            if fx.denied(&a, &b) {
                return;
            }
            // `&dyn Fn(A)` is for no `&dyn Fn(&u8)`, in which the lifetime is any. As types have none, that is one of
            // the first here; so the other goes before it.
            let (x, y) = (g.takes_any_life(a.tok), g.takes_any_life(b.tok));
            let mut fits = |p: &TImpl, t: &TImpl| fx.holds_all_of(p, t);
            let (at, told) = {
                let l = &g.timpls[i.max(j)];
                (l.tok, || {
                    format!(
                        "conflicting implementations of trait `{}` for type `{}`",
                        g.name(g.traits[a.tr as usize].name),
                        g.tyname(g.trargs(a.tr, &l.args)[0])
                    )
                })
            };
            if x != y && !a.neg && !b.neg && if x { fits(&b, &a) } else { fits(&a, &b) } {
                let (c, p) = if x { (i, j) } else { (j, i) };
                if g.timpls[c].par == 0 {
                    g.timpls.at(c).par = p as u32 + 1;
                }
                // Who asks for it is looked at later.
                g.lint.note(at, lint::l::coherence_leak_check, told());
                return;
            }
            fail(at, told());
        } else if g.traits[a.tr as usize].spec & 4 == 0 && fx.near(&a, &b) && !denied_for_all(g, fx, &a, &b) {
            // rustc only warns: types that bind other lifetimes are different ones.
            let l = &g.timpls[i.max(j)];
            g.lint.note(
                l.tok,
                lint::l::coherence_leak_check,
                format!(
                    "conflicting implementations of trait `{}` for type `{}`",
                    g.name(g.traits[a.tr as usize].name),
                    g.tyname(g.trargs(a.tr, &l.args)[0])
                ),
            );
        }
    };
    let many = (g.base.timpls as usize..g.timpls.len())
        .filter(|i| head(&g.timpls[*i]) == ANY)
        .nth(g.crowds.limits.1 as usize)
        .is_some();
    for i in g.base.timpls as usize..g.timpls.len() {
        let a = g.timpls[i];
        if a.part {
            continue;
        }
        if a.neg {
            if !g.is_auto(a.tr) {
                // In no list. Core has `impl<T: ?Sized> !Clone for &mut T`.
                if a.tr <= CLONE
                    && mods(a.args) != 0
                    && (a.tr == CLONE || g.deref(a.args).0 != MUTREF)
                    && !g.in_core(*g.root)
                {
                    fail(
                        a.tok,
                        format!("conflicting implementations of trait `{}`", g.name(g.traits[a.tr as usize].name)),
                    );
                }
                for j in 0..g.timpls.len() {
                    let b = g.timpls[j];
                    if j != i
                        && b.tr == a.tr
                        && (if b.neg {
                            j < i && a.args == b.args
                        } else {
                            fx.conflict(&a, &b) && !fx.denied(&a, &b)
                        })
                    {
                        fail(
                            if b.neg { a.tok } else { g.timpls[i.max(j)].tok },
                            format!("conflicting implementations of trait `{}`", g.name(g.traits[a.tr as usize].name)),
                        );
                    }
                }
                continue;
            }
            if let (0, Tk::Struct(d) | Tk::Enum(d) | Tk::App(d, ..)) = (mods(a.args), g.tys[(a.args & BASE) as usize]) {
                same_bounds(g, fx, &g.adts[d as usize], &a);
            }
        }
        // The library says of `&T` that it is no `DerefMut`, also for a `T` from here.
        let me = g.trargs(a.tr, &a.args)[0];
        if !a.neg && a.tr < g.base.traits && (mods(me) != 0 || g.is_box(me)) {
            for j in 0..g.base.timpls as usize {
                let b = g.timpls[j];
                if b.neg && b.tr == a.tr && !g.is_auto(a.tr) && fx.conflict(&a, &b) {
                    fail(
                        a.tok,
                        format!(
                            "found both positive and negative implementation of trait `{}` for type `{}`",
                            g.name(g.traits[a.tr as usize].name),
                            g.tyname(me)
                        ),
                    );
                }
            }
        }
        let one = |fx: &mut fx::Fx, specs: &mut Vec<(usize, usize)>, j: usize| {
            if !g.timpls[j].part {
                test(fx, specs, i, j)
            }
        };
        let mut l = g.rivals(i, many);
        while let Some((c, _)) = l.next(g) {
            one(fx, &mut specs, c as usize - 1);
        }
        // An associated type may be any type.
        if g.is_proj(head(&a)) && !a.neg {
            for j in 0..g.timpls.len() {
                let b = g.timpls[j];
                if j != i && b.tr == a.tr && !b.neg {
                    one(fx, &mut specs, j);
                }
            }
        }
        // Those for all types in this crate test this one; those of other crates do not.
        if g.base.timpls != 0 && head(&a) != ANY {
            let mut c = g.names.get(TROWN | a.tr, HEAD | ANY).val;
            while c != 0 {
                if c <= g.base.timpls {
                    one(fx, &mut specs, c as usize - 1);
                }
                c = g.timpls[c as usize - 1].next;
            }
        }
    }
    // `default impl`s are in no list.
    if spec {
        for i in (0..g.timpls.len()).filter(|i| g.timpls[*i].part) {
            for j in 0..g.timpls.len() {
                let b = g.timpls[j];
                if j != i
                    && b.tr == g.timpls[i].tr
                    && !b.neg
                    && (!b.part || j < i)
                    && i.max(j) >= g.base.timpls as usize
                {
                    test(fx, &mut specs, i, j);
                }
            }
        }
    }
    if spec {
        inherit(g, &specs);
    }
    if spec && !g.feat(mac::SPECALL) {
        for i in g.base.timpls as usize..g.timpls.len() {
            let a = g.timpls[i];
            if !a.neg && g.traits[a.tr as usize].spec & 4 == 0 && (a.par != 0 || g.traits[a.tr as usize].spec & 3 == 2)
            {
                fx.applies_always(&a);
            }
        }
    }
    if !spec && g.mac.feats.load(Relaxed) & mac::RUSTC != 0 {
        for i in g.base.timpls as usize..g.timpls.len() {
            let a = &g.timpls[i];
            if g.traits[a.tr as usize].spec & 3 == 2 {
                fail(a.tok, "implementing `rustc_specialization_trait` traits is unstable");
            }
        }
    }
}
/// Notes which impl each specializes: `l` has all pairs. Of the impls that one specializes each specializes the next,
/// as they overlap there. Then checks what the impls of this crate lack or replace, now that it is known what they
/// inherit.
#[cold]
fn inherit(g: &'static G, l: &[(usize, usize)]) {
    let above = |c: usize| {
        let (mut n, mut p) = (l.iter().filter(|x| x.0 == c).count(), g.timpls[c].par);
        while p != 0 {
            n += 1;
            p = g.timpls[p as usize - 1].par;
        }
        n
    };
    let near: Vec<_> = l.iter().map(|&(c, p)| (c, above(p), p)).collect();
    for &(c, n, p) in &near {
        if near.iter().all(|x| x.0 != c || x.1 <= n) {
            g.timpls.at(c).par = p as u32 + 1;
        }
    }
    for i in g.base.timpls as usize..g.timpls.len() {
        let im = g.timpls[i];
        if im.neg || im.items as usize + 1 > g.iitems.len() {
            continue;
        }
        let t = g.traits[im.tr as usize];
        if im.tr <= CLONE && !g.by_hand(im.tr, im.args) {
            continue;
        }
        for k in 0..t.nf + t.nc + t.nt {
            let up = if im.par != 0 { g.climb(im.par, k) } else { (0, 0) };
            let (name, given) = if k < t.nf {
                let f = &g.fns[(t.f0 + k) as usize];
                (f.name, f.body != 0)
            } else if k < t.nf + t.nc {
                let c = &g.consts[(t.c0 + k - t.nf) as usize];
                (c.name, has_init(g, c.tok))
            } else {
                let n = g.atys[(t.t0 + k - t.nf - t.nc) as usize].name;
                (n, n == lex::s::IMPL)
            };
            // What the impl right above leaves out is final as well.
            if g.iitems[(im.items + k) as usize] == 0 && up.1 == 0 && k >= t.nf + t.nc && !im.part {
                g.iitems
                    .set((im.items + k) as usize, g.default_type(t.t0 + k - t.nf - t.nc, im.args, im.np));
            }
            if g.iitems[(im.items + k) as usize] == 0 {
                if !given && up.1 == 0 && !im.part && !g.skips(&im, k) {
                    fail(im.tok, format!("not all trait items implemented, missing: `{}`", g.name(name)));
                }
            } else if im.par != 0 && !g.is_default(&g.timpls[im.par as usize - 1], k) {
                let v = g.iitems[(im.items + k) as usize];
                fail(
                    if k < t.nf {
                        g.fns[di(v)].sig
                    } else if k < t.nf + t.nc {
                        g.consts[di(v)].tok
                    } else {
                        im.tok
                    },
                    format!(
                        "`{}` specializes an item from a parent `impl`, but that item is not marked `default`",
                        g.name(name)
                    ),
                );
            }
        }
    }
}
/// A value is moved out of a packed struct to be dropped: its last field must have a size, unless there is nothing to
/// drop.
#[cold]
fn packed_tail(g: &G, a: &Adt) {
    let mut t = g.fields[(a.f0 + a.nf) as usize - 1].ty;
    let mut drops = g.nd(t) != 0;
    // What ends in a parameter may have to be dropped, also if this program has no `Drop`.
    while let Tk::App(d, s, n) = g.tys[t as usize] {
        if d == g.lang[La::MANUALLY as usize] {
            return;
        }
        let d = &g.adts[d as usize];
        t = g.subst(g.fields[(d.f0 + d.nf) as usize - 1].ty, g.tylist.slice(s as usize, n as usize));
    }
    drops |= matches!(g.tys[t as usize], Tk::Param(_) | Tk::Proj(..));
    if drops {
        fail(
            attr::field_at(g, a, a.nf - 1).0,
            format!(
                "the size for values of type `{}` cannot be known: the last field of a packed struct may only be \
                unsized if it does not need drop",
                g.tyname(t)
            ),
        );
    }
}
/// Checks the defaults of associated types: what their traits ask of the types must hold for them, whatever `Self` is.
#[cold]
fn default_types(g: &'static G, fx: &mut fx::Fx, tr: u32) {
    /// `t` with `new` in the place of `old`, as one of the types in a trait reference.
    fn put(g: &G, t: Ty, old: Ty, new: Ty) -> Ty {
        if t == old {
            return new;
        }
        match g.tys[(t & BASE) as usize] {
            Tk::Tuple(a, n) if mods(t) == 0 => g.intern_tuple(
                &g.tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .map(|t| put(g, *t, old, new))
                    .collect::<Vec<_>>(),
            ),
            _ => t,
        }
    }
    let t = g.traits[tr as usize];
    for it in t.t0..t.t0 + t.nt {
        let x = g.atys[it as usize];
        if x.hid == 0 || x.name == lex::s::IMPL || x.np != 0 {
            continue;
        }
        let (at, new) = (x.tok - 1, x.hid - 1);
        fx.enter_wf(0, 0, None, at);
        fx.assume_self(tr);
        fx.assume_all(g.bounds.slice(t.b0 as usize, t.nb as usize));
        let me = g.intern(Tk::Proj(it, fx.identity(tr)));
        if !x.rlx && (g.lacking(new) || fx.unsized_(new)) {
            fail(at, format!("the size of `{}` is not known, as an associated type must be", g.tyname(new)));
        }
        let real = fx.nz(new);
        fx.wf(real, at);
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
            let a = fx.nz(put(g, b.args, me, new));
            fx.demand(b.tr, a, at);
        }
    }
}
/// Checks that types outside of bodies meet the bounds of the structs and enums they apply (if `full`), that the traits
/// of which they name associated types are implemented, and that the bounds of items meet those of the traits in them.
fn well_formed(g: &'static G, fx: &mut fx::Fx, full: bool) {
    // Hardly any trait asks for something other than its supertraits.
    let ask = |t: &Trait| t.nb > t.ns;
    // What is asked of an associated type of a trait of its own may lead back to where it is asked.
    let knot = |b: &Bound| {
        let t = g.bself(b);
        mods(t) == 0 && matches!(g.tys[t as usize], Tk::Proj(i, _) if i >= g.base.atys)
    };
    let more = full
        || g.traits
            .slice(g.base.traits as usize, g.traits.len() - g.base.traits as usize)
            .iter()
            .any(ask)
        || g.bounds
            .slice(g.base.bounds as usize, g.bounds.len() - g.base.bounds as usize)
            .iter()
            .any(|b| b.tr & BIND == 0 && (ask(&g.traits[b.tr as usize]) || knot(b)));
    let j = |t: &Ty| *t != NONE && g.hasj(*t);
    let own = g.atys.slice(0, g.atys.len()).iter().any(|x| x.sized || x.nw != 0);
    for (it, a, tk) in std::mem::take(&mut *g.gats.lock().unwrap()) {
        fx.enter_wf(0, 0, None, tk);
        let a = fx.nz(a);
        fx.own_where(it, a, tk);
    }
    for i in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[i];
        let l = g.tylist.slice(f.params as usize, f.nparams as usize);
        // A body looks at the types itself, but not at what associated types ask for.
        let a = if full {
            l.iter()
                .chain([&f.ret, &f.self_ty])
                .any(|t| *t != NONE && *t & BASE >= t::NPRIM)
        } else {
            (f.body == 0 || own) && l.iter().chain([&f.ret]).any(j)
        };
        let b = more && f.nb != 0;
        if !(a || b) {
            continue;
        }
        fx.enter_wf(0, 0, Some(f), f.sig);
        fx.cur = i as u32;
        if a {
            for t in l.iter().chain([&f.ret]) {
                if *t != NONE {
                    fx.wf_own(*t, f.sig);
                    let t = fx.nz(*t);
                    fx.wf(t, f.sig);
                }
            }
        }
        let around = || {
            g.impls
                .slice(0, g.impls.len())
                .iter()
                .find(|m| g.items(m).iter().any(|x| x.1 == mkdef(d::FN, i as u32)))
                .map_or(f.sig, |m| m.ty_tok)
        };
        if a && f.self_ty != NONE {
            glob::moved(f.sig, around, || {
                let t = fx.nz(f.self_ty);
                fx.wf(t, f.sig);
            });
        }
        if b {
            fx.wf_bounds(f.b0, f.nb as u32, f.sig);
        }
    }
    for i in g.base.adts as usize..g.adts.len() {
        let a = &g.adts[i];
        let l = g.fields.slice(a.f0 as usize, a.nf as usize);
        if a.np == 0 && a.wh != 0 && l.iter().any(|f| j(&f.ty)) {
            continue;
        } // its bounds never hold
        if !(full || more && a.nb != 0 || l.iter().any(|f| j(&f.ty))) {
            continue;
        }
        fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
        attr::each_field(g, a, true, |f| {
            fx.wf_own(f.ty, a.tok - 1);
            let t = fx.nz(f.ty);
            fx.wf(t, a.tok - 1);
        });
        if more {
            fx.wf_bounds(a.b0, a.nb, a.tok - 1);
        }
    }
    if full {
        for i in g.base.consts as usize..g.consts.len() {
            let c = &g.consts[i];
            if c.kind == 1 && c.ty != NONE {
                fx.enter_wf(0, 0, None, c.tok + 1);
                fx.wf(c.ty, c.tok + 1);
            }
        }
    }
    if more {
        for i in g.base.traits as usize..g.traits.len() {
            let t = &g.traits[i];
            if t.nb == 0 && !(t.t0..t.t0 + t.nt).any(|a| g.atys[a as usize].nb != 0) {
                continue;
            }
            fx.enter_wf(0, 0, None, t.tok - 1);
            fx.assume_self(i as u32);
            fx.assume_all(g.bounds.slice(t.b0 as usize, t.nb as usize));
            fx.wf_bounds(t.b0, t.nb, t.tok - 1);
            for x in g.atys.slice(t.t0 as usize, t.nt as usize) {
                // One that stands for `impl Trait` in a fn names the parameters of that.
                if let Some(f) = Some(x.name).filter(|n| *n == lex::s::IMPL).and_then(|_| g.fn_around(t, x)) {
                    let f = &g.fns[f as usize];
                    fx.assume_all(g.bounds.slice(f.b0 as usize, f.nb as usize));
                }
                fx.assume_all(g.bounds.slice(x.w0 as usize, x.nw as usize));
                fx.wf_bounds(x.b0, x.nb, x.tok - 1);
            }
        }
    }
    for i in g.base.timpls as usize..g.timpls.len() {
        let m = g.timpls[i];
        if m.neg || !(full || more && m.nb != 0) {
            continue;
        }
        let t = g.traits[m.tr as usize];
        fx.enter_wf(m.b0, m.nb, None, m.tok);
        fx.wf_bounds(m.b0, m.nb, m.tok);
        if !full {
            continue;
        }
        for t in g.trargs(m.tr, &m.args) {
            let t = fx.nz(*t);
            fx.wf(t, m.tok);
        }
        for (k, v) in g
            .iitems
            .slice((m.items + t.nf + t.nc) as usize, t.nt as usize)
            .iter()
            .enumerate()
        {
            let it = t.t0 + k as u32;
            glob::moved(
                m.tok,
                || g.given_at(&m, it),
                || {
                    if g.atys[it as usize].np != 0 {
                        fx.enter_wf(m.b0, m.nb, None, m.tok);
                        fx.gat_impl(i as u32, &m, it);
                    }
                    if *v == 0 {
                        return;
                    } // inherited, or not needed
                    let x = &g.atys[it as usize];
                    let own = if x.name == lex::s::IMPL {
                        g.fn_around(&t, x).map_or(0, |f| g.iitems[(m.items + f - t.f0) as usize])
                    } else {
                        0
                    };
                    if own != 0 {
                        let f = &g.fns[di(own)];
                        fx.assume_all(g.bounds.slice(f.b0 as usize, f.nb as usize));
                    }
                    let t = fx.nz(*v - 1);
                    fx.wf(t, m.tok);
                    if own != 0 || x.np != 0 {
                        fx.enter_wf(m.b0, m.nb, None, m.tok);
                    }
                },
            );
        }
    }
}

/// Does the impl have a parameter with `#[may_dangle]`?
#[cold]
fn dangle(g: &G, im: &Impl) -> bool {
    let Some(s) = g.syms.find("may_dangle") else {
        return false;
    };
    let (mut p, mut n) = (im.gt & !GC, 0);
    // Only lifetimes.
    if p == 0 {
        p = im.ty_tok;
        while p > 0 && g.tok(p) != lex::kw(lex::s::IMPL) {
            p -= 1;
        }
        p += 1;
    }
    loop {
        let t = g.tok(p);
        if t == lex::k::LT {
            n += 1;
        } else if t == lex::k::GT {
            n -= 1;
        } else if t == lex::tok(lex::k::IDENT, s) {
            return true;
        }
        if n <= 0 || t == lex::k::EOF {
            return false;
        }
        p += 1;
    }
}
/// Has the type or trait `n`, declared around `at` in a library, `#[rustc_has_incoherent_inherent_impls]`?
#[cold]
fn open_to(g: &G, n: u32, at: u32) -> bool {
    use lex::k;
    let Some(s) = g.syms.find("rustc_has_incoherent_inherent_impls") else {
        return false;
    };
    if at >= load::X0 {
        return false;
    }
    let from = g.crate_at(at).tok;
    (from..at).rev().filter(|&q| g.tok(q) == lex::tok(k::IDENT, s)).any(|q| {
        let mut p = q + 2;
        while p < at && g.tok(p) == k::HASH {
            p += 2 + (g.tok(p + 1) >> 6);
        }
        (p..p + 8).any(|p| g.tok(p) == lex::tok(k::IDENT, n))
    })
}
/// Has each item of an inherent impl `#[rustc_allow_incoherent_impl]`?
#[cold]
fn allowed(g: &G, im: &Impl) -> bool {
    use lex::k;
    let Some(s) = g.syms.find("rustc_allow_incoherent_impl") else {
        return false;
    };
    let mut p = im.ty_tok;
    while g.tok(p) & 63 != k::LC {
        if g.tok(p) == k::EOF {
            return false;
        }
        p += if matches!(g.tok(p) & 63, k::LP | k::LB) {
            (g.tok(p) >> 6) + 1
        } else {
            1
        };
    }
    let end = p + (g.tok(p) >> 6);
    p += 1;
    while p < end {
        let mut has = false;
        while g.tok(p) == k::HASH {
            has |= g.tok(p + 2) == lex::tok(k::IDENT, s);
            p += 2 + (g.tok(p + 1) >> 6);
        }
        let mut c = false;
        while p < end {
            c |= g.tok(p) == lex::kw(lex::s::CONST) && g.tok(p + 1) & 63 == k::IDENT;
            let t = g.tok(p) & 63;
            p += if matches!(t, k::LP | k::LB | k::LC) {
                (g.tok(p) >> 6) + 1
            } else {
                1
            };
            if t == k::SEMI || t == k::LC && !c {
                break;
            }
        }
        if !has {
            return false;
        }
    }
    true
}

/// Resolves the header of an inherent impl and enters its items. Those whose name is taken go to `clash`: owner, name,
/// item.
fn inherent_impl(g: &'static G, fx: &mut fx::Fx, im: &Impl, clash: &mut Vec<(Ty, u32, Def)>) {
    fx.reset();
    (fx.p, fx.module, fx.self_ty) = (im.ty_tok, im.module, NONE);
    (fx.rlx, fx.szd) = (0, 0);
    let np = if im.gt != 0 {
        fx.enter_impl(im, NONE, 0);
        fx.generics(im.gt, 0, false).1
    } else {
        0
    };
    let mut own = g.core.0 == *g.root || g.feat(mac::RUSTC) && allowed(g, im);
    let ty = if own || g.feat(mac::EXTTY) || g.edition(fx.p) < "2021" || {
        let mut q = fx.p;
        while g.tok(q) & 63 == lex::k::NTO {
            q += 1;
        }
        g.tok(q) == lex::kw(lex::s::DYN) || g.tok(q) & 63 == lex::k::LP
    } {
        fx.ty_unsized()
    } else {
        fx.ty()
    };
    let object = mods(ty) == 0 && matches!(g.tys[ty as usize], Tk::Dyn(..));
    if own && g.core.0 != *g.root && mods(ty) == 0 {
        if let Some((n, q)) = match g.tys[ty as usize] {
            Tk::Dyn(d, _, _) => (g.shape(d).0 != NONE).then(|| {
                let t = &g.traits[g.shape(d).0 as usize];
                (t.name, t.tok)
            }),
            _ => g.adt(ty).map(|a| (a.name, a.tok)),
        } {
            own = open_to(g, n, q);
        }
    }
    if object && matches!(g.tys[ty as usize], Tk::Dyn(d, _, _) if g.shape(d).0 == NONE) {
        fail(im.ty_tok, "cannot define inherent `impl` for a dyn auto trait");
    }
    if let Tk::Dyn(d, _, _) = g.tys[(ty & glob::BASE) as usize] {
        if object && !own && g.shape(d).0 != NONE && g.shape(d).0 < g.base.traits {
            fail(
                im.ty_tok,
                format!(
                    "cannot define inherent `impl` for a type outside of the crate where the type is defined: `{}`",
                    g.tyname(ty)
                ),
            );
        }
    }
    if g.tok(fx.p) & 63 != lex::k::LC && g.tok(fx.p) != lex::kw(lex::s::WHERE) {
        fail(fx.p, "expected `{`");
    }
    let mut l = vec![];
    fx.self_ty = ty;
    if im.gt != 0 {
        fx.impl_bounds(im.gt, &mut l);
    } else {
        fx.where_bounds(&mut vec![]);
    }
    if fx.deferred {
        return;
    }
    let (b0, nb) = if l.is_empty() {
        (0, 0)
    } else {
        (g.bounds.extend(&l), l.len() as u16)
    };
    if mods(ty) != 0 && !(own && g.deref(ty).0 > MUTREF)
        || mods(ty) == 0
            && !matches!(g.tys[ty as usize], Tk::Struct(_) | Tk::Enum(_) | Tk::App(..))
            && !(own
                && matches!(
                    g.tys[ty as usize],
                    Tk::Prim | Tk::Slice(_) | Tk::Array(..) | Tk::Tuple(..) | Tk::FnPtr(..)
                ))
            && !object
    {
        fail(im.ty_tok, "impl target must be a struct or enum");
    }
    if !own && g.adt(ty).is_some_and(|a| a.ty < g.base.tys) {
        fail(
            im.ty_tok,
            format!(
                "cannot define inherent `impl` for a type outside of the crate where the type is defined: `{}`",
                g.tyname(ty)
            ),
        );
    }
    if np != 0 && !g.settled(ty, np, &l) {
        fail(im.gt & !GC, "an impl's type parameter must appear in its type");
    }
    fx.rlx &= !fx.szd;
    if fx.rlx != 0 {
        fx.sized_args(ty, &l, im.ty_tok, false);
    }
    let owner = g.owner(ty);
    if np == 0 && g.hasj(ty) {
        g.selfj.lock().unwrap().extend(g.items(im).iter().map(|x| x.1));
    }
    for &(n, x, vis) in g.items(im) {
        if dk(x) == d::FN {
            let f = g.fns.at(di(x));
            f.vis = vis;
            f.self_ty = ty;
            f.igt = im.gt;
            (f.b0, f.nb, f.nib) = (b0, nb, nb);
        } else if dk(x) == d::CONST {
            let c = g.consts.at(di(x));
            (c.self_ty, c.igt, c.np, c.b0, c.nb, c.vis) = (ty, im.gt, np, b0, nb as u32, vis);
            g.mark(n, 1);
        } else {
            fail(di(x) as u32, "associated types are only allowed in impls of traits");
        }
        let y = if dk(x) == d::FN && g.in_traits(n) {
            mkdef(d::CANDS, g.cands.extend(&[Cand { def: x, next: 0 }]))
        } else {
            x
        };
        if (own || object) && g.adt(ty).is_none() {
            g.mark(n, 2);
        }
        if !g.names.at(TYOWN | owner, n).define(1, y, 0) {
            clash.push((owner, n, x));
        }
    }
}
/// Items of one name on one type are fine if they are for different arguments. Which of them got into the table first
/// depends on the threads, so nothing may depend on the order of the lists made here. The result: items for types that
/// overlap unless the bounds of one of the impls rule it out, see `twins`; and the name.
fn cands(g: &'static G, fx: &mut fx::Fx, clash: &[(Ty, u32, Def)]) -> Vec<(Def, Def, u32)> {
    let mut twins = vec![];
    let mut bad = ((u32::MAX, "", u32::MAX), String::new(), NONE);
    for &(owner, n, x) in clash {
        let old = g.names.get(TYOWN | owner, n).val;
        // A variant hides all others of its name.
        if dk(old) == d::VARIANT {
            continue;
        }
        let mut c = if dk(old) == d::CANDS {
            di(old) as u32
        } else {
            let c = g.cands.push(Cand { def: old, next: 0 });
            g.names.set(TYOWN | owner, n, 1, mkdef(d::CANDS, c));
            c
        };
        let of = |x: Def| match dk(x) {
            d::FN => {
                let f = &g.fns[di(x)];
                ((f.self_ty, f.igt), f.sig)
            }
            d::CONST => {
                let c = &g.consts[di(x)];
                ((c.self_ty, c.igt), c.tok)
            }
            _ => ((owner, 0), 1),
        };
        let (ty, tok) = of(x);
        loop {
            let Cand { def, next } = g.cands[c as usize];
            let o = of(def);
            if fx.overlap_sized(o.0, ty) {
                if [def, x].iter().any(|x| {
                    dk(*x) == d::FN && g.fns[di(*x)].nib != 0 || dk(*x) == d::CONST && g.consts[di(*x)].nb != 0
                }) {
                    twins.push((def, x, n));
                    if next == 0 {
                        break;
                    }
                    c = next - 1;
                    continue;
                }
                let q = which(g, o.1, tok);
                bad = bad.min((g.order(q), format!("duplicate definitions with name `{}`", g.name(n)), q));
            }
            if next == 0 {
                break;
            }
            c = next - 1;
        }
        g.cands.at(c as usize).next = g.cands.push(Cand { def: x, next: 0 }) + 1;
    }
    if bad.2 != NONE {
        fail(bad.2, bad.1);
    }
    twins
}
/// Of two items with one name whose names end at `a` and `b`: the later one if both are in one impl, else the earlier
/// one, as rustc does.
#[cold]
fn which(g: &G, a: u32, b: u32) -> u32 {
    let mut q = a.min(b);
    while q < a.max(b) && !matches!(g.tok(q) & 63, lex::k::RC | lex::k::EOF) {
        q += if mac::opens(g.tok(q)) { g.tok(q) >> 6 } else { 0 } + 1;
    }
    let l = [a, b].map(|t| g.srcpos(t - 1)); // the name, if it is not generic
    if q >= a.max(b) {
        l.into_iter().max_by_key(|q| g.order(*q)).unwrap()
    } else {
        l.into_iter().min_by_key(|q| way(g, *q)).unwrap()
    }
}
/// The places of the `mod x;` that lead from the root to the file of `q`, then `q`: this sorts places as they are read,
/// files in the place of their `mod x;`.
#[cold]
fn way(g: &G, q: u32) -> Vec<u32> {
    let mut l = vec![q];
    let mut file = g.cut(q).map(|c| c.file);
    while let Some(f) = file {
        if f.at == 0 {
            break;
        }
        l.push(f.at);
        file = f.up;
    }
    l.reverse();
    l
}
/// Where the second `type n` is in the impl whose type is at `p`.
#[cold]
fn twice_at(g: &G, p: u32, n: u32) -> u32 {
    let is = |q: &u32| g.tok(*q) == lex::tok(lex::k::IDENT, n) && g.tok(q - 1) == lex::kw(lex::s::TYPE);
    (p..p + 100_000)
        .take_while(|q| g.tok(*q) & 63 != lex::k::EOF)
        .filter(is)
        .nth(1)
        .unwrap_or(p)
}
/// Do the impls that `l` are of overlap? As for impls of a trait, once all of these are known.
#[cold]
#[inline(never)]
fn twins(g: &'static G, fx: &mut fx::Fx, l: &[(Def, Def, u32)]) {
    // What each stands for, as an impl of a trait that has the type as its argument.
    let of = |x: Def| {
        let (args, np, b0, nb, tok) = if dk(x) == d::FN {
            let f = &g.fns[di(x)];
            (f.self_ty, f.np as u32, f.b0, f.nib as u32, f.sig)
        } else {
            let c = &g.consts[di(x)];
            (c.self_ty, c.np, c.b0, c.nb, c.tok)
        };
        TImpl { args, np, b0, nb, tok, rlx: u64::MAX, ..Default::default() }
    };
    let bad = l
        .iter()
        .filter_map(|&(x, y, n)| {
            let (a, b) = (of(x), of(y));
            (fx.conflict(&a, &b) || fx.near(&a, &b)).then(|| {
                let q = which(g, a.tok, b.tok);
                (g.order(q), n, q)
            })
        })
        .min_by_key(|x| x.0);
    if let Some((_, n, q)) = bad {
        fail(q, format!("duplicate definitions with name `{}`", g.name(n)));
    }
}
/// `f(fx, i, out)` for all `i < n`, by several threads in batches of `N`, each with a list `out`; these in order. What
/// needs a constant evaluated or an alias resolved (`Fx::deferred`: `f` must then write nothing) is done afterwards by
/// one thread, because that memoises into shared tables; `before` gets the numbers of these first.
fn each<R: Send>(
    g: &'static G,
    fx: &mut fx::Fx,
    threads: usize,
    n: usize,
    f: impl Fn(&mut fx::Fx, usize, &mut Vec<R>) + Sync,
    before: impl FnOnce(&[usize]),
) -> Vec<R> {
    const N: usize = 128;
    let l = par::map(
        threads.min(n / (4 * N) + 1),
        n.div_ceil(N),
        |_| fx::Fx::new(g),
        |fx, b| {
            let (mut out, mut late) = (vec![], vec![]);
            let (mut i, end) = (b * N, n.min((b + 1) * N));
            while i < end {
                let r = guard(|| {
                    while i < end {
                        (fx.nolazy, fx.deferred) = (true, false);
                        f(fx, i, &mut out);
                        if fx.deferred {
                            late.push(i);
                        }
                        i += 1;
                    }
                });
                // What went wrong after a wrong guess does not count.
                if let Err(e) = r {
                    let d = fx.deferred;
                    *fx = fx::Fx::new(g);
                    if !d {
                        return Err(e);
                    }
                    late.push(i);
                    i += 1;
                }
            }
            Ok((out, late))
        },
    );
    let (mut out, mut late) = (vec![], vec![]);
    for r in l {
        match r {
            Ok((o, l)) => {
                out.extend(o);
                late.extend(l);
            }
            Err(e) => std::panic::resume_unwind(Box::new(e)),
        }
    }
    fx.nolazy = false;
    before(&late);
    for i in late {
        fx.deferred = false;
        f(fx, i, &mut out);
    }
    out
}

/// Lays type `t` out. If it is too big, that is an error only where a value of it is needed.
fn laid(g: &G, t: Ty) {
    if let Err(e) = guard(|| g.layout(t)) {
        if !glob::too_big(&e.msg) {
            std::panic::resume_unwind(Box::new(e));
        }
        g.bigs.store(true, Relaxed);
    }
}
/// Some type is too big: no fn that is made, as far as names tell, may have it as parameter or result.
#[cold]
fn big_signatures(g: &G, lib: bool) {
    use lex::{k, kw, s};
    let exports: Vec<u32> = g.exports.lock().unwrap().iter().map(|e| e.0).collect();
    let public = |sig: u32| (sig.saturating_sub(7)..sig).any(|q| g.tok(q) == kw(s::PUB) && g.tok(q + 1) & 63 != k::LP);
    let last = g.crates.last().map_or(0, |c| c.tok);
    for i in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[i];
        if f.body == 0 || f.np != 0 || f.tr != 0 || f.self_ty != NONE || f.derived() || f.sig < last {
            continue;
        }
        let named = || {
            g.files
                .cuts
                .iter()
                .filter(|c| c.base >= last)
                .any(|c| (c.base..c.base + c.n).any(|q| q != f.sig - 1 && g.tok(q) == g.tok(f.sig - 1)))
        };
        if !(exports.contains(&(i as u32)) || if lib { public(f.sig) } else { named() }) {
            continue;
        }
        for t in g.tylist.slice(f.params as usize, f.nparams as usize).iter().chain([&f.ret]) {
            if mods(*t) == 0 && !g.hasj(*t) && !g.no_size(*t) {
                glob::moved(0, || f.sig - 1, || g.layout(*t));
            }
        }
    }
}
/// Evaluates the discriminants of enum `a`; no two may be the same.
fn discs(g: &G, a: &Adt) {
    for v in a.variants..a.variants + a.nvariants {
        g.disc(v as usize);
    }
    let vs = g.variants.slice(a.variants as usize, a.nvariants as usize);
    if a.repr & attr::C != 0 && a.repr >> attr::INT != 0 && vs.iter().all(|v| v.kind == 2) {
        fail(attr::attr_of(g, a.tok - 1, "repr"), "conflicting representation hints");
    }
    if vs.iter().all(|v| v.tok == 0) {
        return;
    }
    if vs[0].state == 3 {
        return wide_discs(g, a);
    }
    let mut l: Vec<(i64, u32)> = vs.iter().map(|v| (v.disc, v.tok)).collect();
    l.sort_unstable();
    for w in l.windows(2) {
        if w[0].0 == w[1].0 {
            fail(a.tok - 1, format!("discriminant value `{}` assigned more than once", w[0].0));
        }
    }
}
/// The same for discriminants of 128 bits, which must also differ in what tells them apart.
#[cold]
fn wide_discs(g: &G, a: &Adt) {
    let mut l: Vec<(i64, i128)> = (a.variants..a.variants + a.nvariants)
        .map(|v| (g.disc(v as usize), g.disc128(v as usize)))
        .collect();
    l.sort_unstable();
    for w in l.windows(2) {
        let d = w[0].1;
        if d == w[1].1 {
            let d = if a.repr >> attr::INT == t::U128 {
                (d as u128).to_string()
            } else {
                d.to_string()
            };
            fail(a.tok - 1, format!("discriminant value `{d}` assigned more than once"));
        }
        if w[0].0 == w[1].0 {
            fail(a.tok - 1, "unsupported: these discriminants of 128 bits, two of which look the same to us");
        }
    }
}

/// Resolves impl headers, field types, discriminants, signatures and constants.
/// `lib`: there is no `main`.
/// `f()`; an error without a place is at `tok`.
fn placed<R>(tok: u32, f: impl FnOnce() -> R) -> R {
    guard(f).unwrap_or_else(|mut e| {
        if e.tok == 0 {
            e.tok = tok;
        }
        std::panic::resume_unwind(Box::new(e))
    })
}
fn signatures(g: &'static G, threads: usize, lib: bool) {
    let mut fx = fx::Fx::new(g);
    let tr = g.traits.len() as u32 > NBT;
    if tr {
        traits(g);
    }
    let impls = g.impls.slice(0, g.impls.len());
    let late = std::cell::RefCell::new(vec![]);
    let clash = each(
        g,
        &mut fx,
        threads,
        impls.len(),
        |fx, i, clash| {
            fx.lf = 0;
            if impls[i].for_tok != 0 {
                trait_impl(g, fx, &impls[i])
            } else {
                inherent_impl(g, fx, &impls[i], clash)
            }
            if fx.lf != 0 || impls[i].lt != 0 {
                g.note_life(0, i);
            }
        },
        |l| {
            // What those run, for constants in their headers, may need the others.
            let mut l = l.iter().peekable();
            for (i, im) in impls.iter().enumerate() {
                if l.next_if_eq(&&i).is_some() {
                    late.borrow_mut().push(i);
                } else if im.for_tok != 0 && !for_proj(g, im) {
                    link_impl(g, im);
                }
            }
        },
    );
    let twin = cands(g, &mut fx, &clash);
    for i in late.into_inner() {
        let im = &impls[i];
        if im.for_tok != 0 && !for_proj(g, im) {
            link_impl(g, im);
        }
    }
    let der0 = g.timpls.len();
    if g.core.0 != 0 {
        subt(" headers");
        derives(g);
        subt(" derives");
    } else if let Some(a) = (g.base.adts as usize..g.adts.len())
        .map(|i| &g.adts[i])
        .find(|a| a.der & 127 != 0)
    {
        fail(a.tok, "unsupported derive without our core");
    }
    // What core has to drop only matters to those who use it. What macros that are programs will write is not known.
    // The future of an `async fn` counts as one that has something to drop, which tells if it is kept until its scope
    // ends.
    if *g.mac.procs || g.syms.drops.lock().unwrap().iter().any(|s| g.leads(*s)) || g.syms.occurs("await") {
        *g.mayd.get_mut() = true;
    }
    if *g.dr && !g.base.dr {
        g.list_item(
            lex::s::FDROP,
            g.titems
                .push(TItem { def: mkdef(d::FN, g.traits[DROP as usize].f0), tr: DROP, next: 0, n: 0 }),
        );
    }
    let tr = tr || *g.mayd || *g.hc;
    *g.ready.get_mut() = 1;
    if tr {
        for (i, im) in impls.iter().enumerate() {
            if im.for_tok != 0 {
                fx.lf = 0;
                impl_types(g, &mut fx, im, im.id as usize);
                if fx.lf != 0 {
                    g.note_life(0, i);
                }
            }
        }
    }
    *g.ready.get_mut() = 2;
    if tr {
        plain_heads(g, &mut fx, impls);
    }
    // `impl Bar<<Foo as T>::A>`.
    let l = std::mem::take(&mut *g.selfj.lock().unwrap());
    for x in l {
        fx.reset();
        match dk(x) {
            d::FN => {
                let f = g.fns.at(di(x));
                (fx.p, fx.module) = (f.sig, f.module);
                f.self_ty = fx.nz(f.self_ty);
            }
            _ => {
                let c = g.consts.at(di(x));
                (fx.p, fx.module) = (c.tok, c.module);
                c.self_ty = fx.nz(c.self_ty);
            }
        }
    }
    for i in g.base.adts as usize..g.adts.len() {
        let a = *g.adts.at(i);
        if a.np == 0 && a.wh == 0 {
            continue;
        }
        let mut l = vec![];
        fx.lf = 0;
        fx.enter_adt(&a);
        if a.wh != 0 {
            (fx.p, fx.own_adt) = (a.wh, i as u32);
            fx.where_bounds(&mut l);
            fx.own_adt = NONE;
        }
        fx.param_bounds(a.gt, &mut l, true);
        if fx.lf != 0 {
            g.note_life(1, i);
        }
        if a.np != 0 && !l.is_empty() {
            let x = g.adts.at(i);
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
            *g.adtb.get_mut() = true;
            g.wfs.store(true, Relaxed);
        }
        // One that names a lifetime counts within the type, also if it never holds; any other is looked at by itself.
        else if !l.is_empty() {
            let x = g.adts.at(i);
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        }
    }
    // What a constant means may depend on it.
    let spec = tr && g.feat(mac::SPECIAL);
    if spec {
        overlaps(g, &mut fx);
    }
    subt("impls");
    // A constant that one of these needs may need others.
    for i in g.base.adts as usize..g.adts.len() {
        placed(g.adts[i].tok, || ceval::fields(g, i as u32));
    }
    occur_lifetimes(g);
    occur(g);
    finite(g);
    subt("fields");
    if der0 != g.timpls.len() {
        derived_bounds(g, der0);
    }
    for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
        if a.nvariants != 0 {
            discs(g, a);
        }
    }
    subt("discs");
    // Those of a library go to its file, so their order matters.
    let (b, n) = (g.base.adts as usize, g.adts.len() - g.base.adts as usize);
    let waits = |a: &Adt| {
        let r = g.aliased.load(Relaxed)
            && g.has_opaque(
                if a.np == 0 {
                    a.ty
                } else {
                    g.intern_app(
                        match g.tys[a.ty as usize] {
                            Tk::Struct(d) | Tk::Enum(d) => d,
                            _ => return false,
                        },
                        &(0..a.np).map(|i| t::PARAM0 + i as u32).collect::<Vec<_>>(),
                    )
                },
                0,
            );
        if r {
            g.later.lock().unwrap().push(a.ty);
        }
        r
    };
    // Its bounds never hold.
    let vain = |a: &Adt| g.fields.slice(a.f0 as usize, a.nf as usize).iter().any(|f| g.hasj(f.ty));
    let l = par::map(
        if lib { 1 } else { threads.min(n / 64 + 1) },
        n.div_ceil(32),
        |_| (),
        |_, k| {
            guard(|| {
                for i in b + k * 32..b + n.min((k + 1) * 32) {
                    let a = &g.adts[i];
                    placed(a.tok, || {
                        if waits(a) || a.wh != 0 && a.np == 0 && vain(a) {
                        } else if a.np == 0 {
                            laid(g, a.ty);
                        } else if a.kind == 3 {
                            g.discs(i as u32);
                        }
                    })
                }
            })
        },
    );
    for r in l {
        if let Err(e) = r {
            std::panic::resume_unwind(Box::new(e));
        }
    }
    if g.aliased.load(Relaxed) {
        g.unlaid(&g.later.lock().unwrap());
    }
    subt("layouts");
    *g.ready.get_mut() = 3;
    for i in b..g.adts.len() {
        let a = &g.adts[i];
        if a.repr & attr::TRANSPARENT != 0 || a.repr & attr::SIMD != 0 && a.kind != 3 {
            attr::thin(g, &g.adts[i]);
        }
        if a.repr & (attr::C | attr::PACKED) == attr::C | attr::PACKED {
            attr::aligned_within(g, a);
        }
    }
    let mut fx = fx::Fx::new(g);
    collect::within_check(g);
    fn_signatures(g, &mut fx, threads);
    if g.bigs.load(Relaxed) {
        big_signatures(g, lib);
    }
    *g.sigs.get_mut() = true;
    if tr {
        for i in g.base.timpls as usize..der0 {
            fx.opaque_rets(&g.timpls[i]);
        }
    }
    if g.aliased.load(Relaxed) || !g.definers.lock().unwrap().is_empty() {
        fx::opaque::link(g, &mut fx);
    }
    g.check_dyns();
    g.check_odds();
    subt("fnsigs");
    cabi::check(g);
    if tr {
        self_by_value(g);
        if !spec {
            overlaps(g, &mut fx);
        }
    }
    if !twin.is_empty() {
        twins(g, &mut fx, &twin);
    }
    subt("overlaps");
    // What a trait says of its own is wrong there, not where an impl takes it.
    if tr {
        for i in g.base.atys as usize..g.atys.len() {
            let x = &g.atys[i];
            if x.hid != 0 && x.tr & OPAQUE == 0 && x.name != lex::s::IMPL {
                default_types(g, &mut fx, x.tr);
            }
        }
    }
    for i in g.base.timpls as usize..der0 {
        fx.check_impl(i as u32, &g.timpls[i]);
    }
    if g.feat(mac::CONSTT) {
        fx::cond::places(g);
    }
    if g.feat(mac::STAGED) && !inside() {
        attrform::staged(g);
    }
    subt("check impls");
    if der0 != g.timpls.len() {
        derived_fields(g, &mut fx, der0);
    }
    subt("derived fields");
    if g.packed.load(Relaxed) {
        for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
            if a.repr & attr::PACKED != 0 && a.tail != t::UNIT {
                packed_tail(g, a);
            }
        }
    }
    // For core alone it is hardly ever needed; an alias of another crate may hide one.
    if !inside() {
        fx.open_decls();
    }
    if tr {
        well_formed(g, &mut fx, *g.adtb && (g.wfs.load(Relaxed) || !g.only_std()));
    }
    if *g.mayd {
        drop_bounds(g, &mut fx);
    }
    if tr && !inside() {
        for i in g.base.timpls as usize..g.timpls.len() {
            let im = &g.timpls[i];
            if im.nb != 0 {
                g.no_cycle(im);
            }
        }
    }
    if g.lang[La::COERCE as usize] != 0 {
        coercions(g, &mut fx);
    }
    copy_fields(g, &mut fx);
    if g.unions.load(Relaxed) {
        unions(g, &mut fx);
    }
    if *g.hc || g.packed.load(Relaxed) {
        copies(g, &mut fx);
    }
    let mut flats = std::mem::take(&mut *g.flats.lock().unwrap());
    flats.sort_by_key(|x| x.0);
    for (q, b) in flats {
        fx.reset();
        let a = fx.nz(b.args);
        if !g.holds(b.tr, a, 0) {
            fail(
                q,
                if b.tr & BIND != 0 {
                    "type mismatch resolving an associated type in a bound".into()
                } else {
                    g.unmet(b.tr, a)
                },
            );
        }
    }
    if !inside() && *g.main != NONE && g.mac.limit.load(Relaxed) == 0 {
        fail(0, "queries overflow the depth limit!");
    }
    if *g.procmac {
        macro_crate(g, &mut fx);
    }
    let mut nostd = false;
    if *g.procmac && !*g.testing {
        let f = g.fns.at(*g.start as usize);
        let l = [t::ISIZE, g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR)];
        (f.body, f.params, f.nparams, f.ret) = (f.sig, g.tylist.extend(&l), 2, t::ISIZE);
    } else if *g.testing {
        for t in &g.test_fns() {
            let mf = g.fns[t.f as usize];
            if mf.self_ty != NONE || mf.tr != 0 {
                fail(t.at, "the `#[test]` attribute may only be used on a free function");
            }
            if mf.asyn {
                fail(t.at, "async functions cannot be used for tests");
            }
            if t.flags & 4 != 0 {
                if mf.nparams != 1 {
                    fail(
                        attr::head_of(g, mf.sig - 1),
                        "functions used as benches must have signature `fn(&mut Bencher) -> impl Termination`",
                    );
                }
                let x = g.tylist[mf.params as usize];
                if mods(x) == 0
                    || g.deref(x).0 != MUTREF
                    || g.adt(g.deref(x).1).is_none_or(|a| g.name(a.name) != "Bencher")
                {
                    fail(mf.sig, format!("mismatched types: expected `&mut Bencher`, found `{}`", g.tyname(x)));
                }
            } else if mf.nparams != 0 {
                fail(attr::head_of(g, mf.sig - 1), "functions used as tests can not have any arguments");
            }
            if mf.np != 0 {
                fail(
                    attr::head_of(g, mf.sig - 1),
                    "functions used as tests can not have any non-lifetime generic parameters",
                );
            }
            if t.flags & 6 == 2 && g.tok(mf.sig + (g.tok(mf.sig) >> 6) + 1) == lex::k::ARROW {
                fail(attr::head_of(g, mf.sig - 1), "functions using `#[should_panic]` must return `()`");
            }
            if mf.opaques == 0
                && mf.ret != t::UNIT
                && mf.ret != t::NEVER
                && !g.holds(g.real_std("process", "Termination", 0).map_or(NONE, |t| di(t) as u32), mf.ret, 0)
            {
                fail(mf.sig, format!("the trait bound `{}: Termination` is not satisfied", g.tyname(mf.ret)));
            }
        }
        let f = g.fns.at(*g.start as usize);
        // Only native programs get the arguments that way.
        let l = if g.pw == 8 {
            vec![t::ISIZE, g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR)]
        } else {
            vec![]
        };
        (f.body, f.params, f.nparams, f.ret) = (f.sig, g.tylist.extend(&l), l.len() as u32, t::ISIZE);
    } else if !lib && *g.start == 0 && g.firsts.lock().unwrap().iter().any(|x| x.1 >= attr::FIRST) {
        fail(0, "unsupported: code that runs before `main`, in a program without that of Rust");
    } else if !lib && *g.main != u32::MAX && !g.feat(mac::NOMAIN) {
        let mf = g.fns[*g.main as usize];
        if mf.asyn {
            fail(mf.sig, "`main` function is not allowed to be `async`");
        }
        if mf.feat {
            fail(mf.sig, "`main` function is not allowed to have `#[target_feature]`");
        }
        if mf.track {
            fail(
                attr::attr_of(g, mf.sig - 1, "track_caller"),
                "`main` function is not allowed to be `#[track_caller]`",
            );
        }
        if mf.gt != 0 || matches!(g.tok(mf.sig - 1), lex::k::GT | lex::k::SHR) {
            fail(mf.sig - 1, "`main` function is not allowed to have generic parameters");
        }
        if g.find_where(mf.sig) != 0 {
            fail(mf.sig, "`main` function is not allowed to have a `where` clause");
        }
        if mf.nparams != 0 {
            fail(mf.sig, "`main` function must take no arguments");
        }
        if mf.cabi || mf.unsaf {
            fail(mf.sig, "`main` function has wrong type");
        }
        let real = g.real_std("rt", "lang_start", 1);
        if (real.is_none() || !matches!(g.unseen.std, 0 | NONE)) && g.lang[La::VALIST as usize] != 0 {
            nostd = true;
        }
        if real.is_some() {
            let tr = g.real_std("process", "Termination", 0).map_or(NONE, |t| di(t) as u32);
            // An opaque type is looked at in the call.
            if tr == NONE || mf.opaques == 0 && mf.ret != t::UNIT && !g.holds(tr, mf.ret, 0) {
                fail(mf.sig, format!("`main` has invalid return type `{}`", g.tyname(mf.ret)));
            }
            let f = g.fns.at(*g.start as usize);
            let l = if g.target.os != "wasi" {
                vec![t::ISIZE, g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR)]
            } else {
                vec![]
            };
            (f.body, f.params, f.nparams, f.ret) = (mf.sig, g.tylist.extend(&l), l.len() as u32, t::ISIZE);
            *g.main.get_mut() = *g.start;
        }
    }
    *g.nstr0.get_mut() = g.objs.len() as u32;
    ceval::all(g);
    for c in g.consts.slice(g.base.consts as usize, g.consts.len() - g.base.consts as usize) {
        if c.kind != 0 && c.ty >= t::NEVER && mods(c.ty) == 0 && g.lx(c.ty).un {
            fail(c.tok - 1, "static of uninhabited type");
        }
    }
    let sync = g.lang[La::SYNC as usize];
    if !g.marks.lock().unwrap().is_empty() {
        attrform::later(g, lib);
    }
    if nostd {
        g.lasts.lock().unwrap().push(CompileError {
            tok: 0,
            msg: "using `fn main` requires the standard library".into(),
            at: None,
        });
    }
    for &(c, n) in g.exports.lock().unwrap().iter() {
        if n == attr::ALLOCATOR && c & !attr::OWN >= g.base.consts {
            let c = &g.consts[(c & !attr::OWN) as usize];
            let tr = g.galloc_fn(0).map_or(0, |x| x.0);
            if !g.holds(tr, c.ty, 0) {
                fail(c.tok + 1, format!("the trait bound `{}` is not satisfied", g.brname(tr, c.ty)));
            }
        }
    }
    if g.core.0 != 0 {
        for c in &g.consts.slice(g.base.consts as usize, g.consts.len() - g.base.consts as usize)[..] {
            if c.kind == 1 && !c.tls && has_init(g, c.tok) && !g.holds(sync, c.ty, 0) {
                fail(c.tok + 1, format!("`{}` cannot be shared between threads safely", g.tyname(c.ty)));
            }
        }
    }
    if tr {
        for c in g.base.consts as usize..g.consts.len() {
            fx.check_const(c);
        }
    }
    subt("consts");
    life::check(g);
    subt("lifetimes");
    *g.nstr1.get_mut() = g.objs.len() as u32;
}
