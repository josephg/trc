//! PROTOTYPE: many crates in one process, without images between them. When the signatures of a library are known its
//! tables simply stay, and the next crate gets a `G` of its own that has the same tables and goes on numbering behind
//! them. What `image::save` and `Image::load` do through a file is done here by handing over a few pointers and lists.
//! `DERUST_TREE` names a file with one call a line, its arguments parted by 0x1f, each crate after those it needs;
//! an argument that begins with 0x1e is a variable of the environment, one with 0x1d the directory.
use crate::{
    drive::{self, Job, Stop},
    glob::*,
    image::{self, Free, Image},
    load::{Libs, X0},
    opts, pm, target, util,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::Arc;

/// The last library that was read, for the next crate.
static LAST: Phase<Option<&'static G>> = Phase::new(None);
/// Are libraries kept and not written?
pub static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
use util::Phase;

/// Is there more than one crate to come?
pub static MANY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The constants that somebody looked at since the last crate: those of others get back what they had in `close`.
static TOUCHED: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(vec![]);
#[inline]
pub fn touch(c: usize) {
    if on() {
        TOUCHED.lock().unwrap().push(c);
    }
}
/// These, if they were noted.
pub fn touched() -> (bool, Vec<usize>) {
    (on(), std::mem::take(&mut *TOUCHED.lock().unwrap()))
}

pub fn on() -> bool {
    ON.load(Relaxed)
}
/// Are the bodies of this library to be checked? Not those of others, as rustc's `--cap-lints` tells.
pub fn checks(o: &opts::Opts) -> bool {
    match std::env::var("TREE_CHECK").as_deref() {
        Ok("all") => true,
        Ok("fork") => CHECK.load(Relaxed),
        Ok("none") => false,
        _ => !o.outer,
    }
}

unsafe fn copy<T>(x: &T) -> T {
    std::ptr::read(x)
}

/// Where the next crate may put its text and tokens: behind those of `g`.
fn free(g: &G) -> Free {
    let l = g.files.own();
    let last = |of: &dyn Fn(&crate::load::Cut) -> usize| l.iter().map(|c| of(c)).max().unwrap_or(0);
    let text = last(&|c| c.file.e.max(c.e) + crate::load::PAD);
    let toks = last(&|c| (c.base + c.n) as usize + 2);
    Free { text: text.next_multiple_of(util::PAGE), toks: toks.next_multiple_of(util::PAGE) }
}

/// The tables of `old` become those of `new`, which nobody else has yet.
pub fn tables(old: &G, new: &mut G) {
    macro_rules! same { ($($f:ident)*) => { $(new.$f = unsafe { copy(&old.$f) };)* } }
    same! { modules globs adts variants fields fns consts aliases traits atys titems timpls iitems bounds cands tys
        tylist gp lay appoff offs lxi lxs shapes clos tsym patsym insts pbatch kinsts lib_impls tymap shapemap }
    new.crowds.go_on(&old.crowds, old.timpls.len());
    new.mac.defs = unsafe { copy(&old.mac.defs) };
    new.mac.scopes = unsafe { copy(&old.mac.scopes) };
    new.mac.paths = unsafe { copy(&old.mac.paths) };
    // What the library asked for is made again for the program.
    new.insts.set_len(old.base.insts as usize);
    new.pbatch.set_len((old.base.insts as usize).min(new.pbatch.len()));
    new.kinsts.set_len(old.base.kinsts as usize);
}

/// The symbols, which the lexer needs first.
pub fn symbols(old: &G, new: &G) {
    let end = |n: usize| (n + 1).next_multiple_of(1 << 6);
    new.mac.text.0.store(end(old.mac.text.0.load(Relaxed)), Relaxed);
    let (mine, theirs) = (new.syms.get_mut(), old.syms.get_mut());
    let (strict, e15, e24, places) = (mine.strict, mine.e15, mine.e24, mine.places);
    unsafe { std::ptr::write(mine, copy(theirs)) };
    mine.text_at(&new.mac.text.0, new.src, strict);
    (mine.e15, mine.e24, mine.places) = (e15, e24, places);
    mine.rules.store(false, Relaxed);
    mine.includes.store(false, Relaxed);
    unsafe {
        std::ptr::write(&mut mine.spots, Default::default());
        std::ptr::write(&mut mine.drops, Default::default());
    }
}

/// All else that `Image::load` would do.
pub fn enter(old: &G, new: &G, base: &Image) {
    base.load_code(new);
    unsafe { std::ptr::write(new.names.get_mut(), copy(&*old.names)) };
    macro_rules! same { ($($f:ident)*) => { $(*new.$f.get_mut() = *old.$f;)* } }
    same! { dr hc adtb core prel lang }
    *new.has_externs.get_mut() = image::externs(old);
    *new.mayd.get_mut() |= *old.mayd;
    *new.mac.core.get_mut() = *old.mac.core;
    *new.mac.procs.get_mut() = *old.mac.procs;
    new.mac.list.set_len(new.mac.defs.len());
    new.mac.xnext.0.store((old.mac.xnext.0.load(Relaxed) + 64).next_multiple_of(64), Relaxed);
    new.packed.store(old.packed.load(Relaxed), Relaxed);
    new.owned.store(old.owned.load(Relaxed), Relaxed);
    macro_rules! take { ($($f:ident)*) => { $(*new.$f.lock().unwrap() = std::mem::take(&mut *old.$f.lock().unwrap());)* } }
    take! { exports ctors firsts oimpls kdefs binders }
    new.aliased.store(!new.oimpls.lock().unwrap().is_empty() || !new.kdefs.lock().unwrap().is_empty(), Relaxed);
    *new.mac.logs.get_mut() = std::mem::take(old.mac.logs.get_mut());
    *new.mac.made.get_mut() = std::mem::take(old.mac.made.get_mut());
    *new.mac.renamed.get_mut() = std::mem::take(old.mac.renamed.get_mut());
    *new.files.old.get_mut() = std::mem::take(old.files.old.get_mut());
    *new.crates.get_mut() = std::mem::take(old.crates.get_mut());
}

/// The signatures of a library are known, and its bodies checked: puts what others will ask of it where they look.
pub fn finish(g: &'static G, id: u64) {
    image::leave(g, id);
    *LAST.get_mut() = Some(g);
}

/// The text of the first file of a crate, behind that of `old`.
pub fn read(old: &G, path: &str, at: usize) -> std::io::Result<(&'static [u8], usize)> {
    let t = std::fs::read(path)?;
    if at + t.len() + util::PAGE > crate::load::MADE {
        return Err(std::io::Error::other("file too large"));
    }
    unsafe { std::ptr::copy_nonoverlapping(t.as_ptr(), old.src.as_ptr().add(at) as *mut u8, t.len()) };
    Ok((old.src, t.len()))
}

/// Those of `-L` of all calls.
static DIRS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(vec![]);
struct Call {
    o: opts::Opts,
    vars: Vec<(String, String)>,
    dir: String,
}

fn calls(path: &str) -> Vec<Call> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.lines()
        .map(|l| {
            let (mut vars, mut dir, mut args) = (vec![], String::new(), vec![]);
            for a in l.split('\x1f') {
                match a.chars().next() {
                    Some('\x1e') => vars.extend(a[1..].split_once('=').map(|x| (x.0.into(), x.1.into()))),
                    Some('\x1d') => dir = a[1..].into(),
                    _ => args.push(a.to_string()),
                }
            }
            let o = opts::parse(args.leak());
            for d in image::DIRS.lock().unwrap().iter() {
                let mut l = DIRS.lock().unwrap();
                if !l.contains(d) {
                    l.push(d.clone());
                }
            }
            Call { o, vars, dir }
        })
        .collect()
}

/// Puts the variables of one call in place of those of the one before.
fn surroundings(c: &Call) {
    for (n, _) in std::env::vars() {
        if n.starts_with("CARGO_") && n != "CARGO_HOME" || n == "OUT_DIR" {
            std::env::remove_var(n);
        }
    }
    for (n, v) in &c.vars {
        std::env::set_var(n, v);
    }
    if !c.dir.is_empty() {
        let _ = std::env::set_current_dir(&c.dir);
    }
}

/// Reads all libraries of the file, and leaves the program `o` to `drive`, with what it stands on.
pub fn run(path: &str, o: &opts::Opts) -> i32 {
    let mut dirs = image::DIRS.lock().unwrap().clone();
    let mut all = calls(path);
    dirs.append(&mut DIRS.lock().unwrap());
    dirs.dedup();
    *image::DIRS.lock().unwrap() = dirs;
    // Not for the compilers that make the images of the library.
    std::env::remove_var("DERUST_TREE");
    let start = std::time::Instant::now();
    // Those of the program itself, which is the last one.
    let vars = std::env::vars().filter(|x| x.0.starts_with("CARGO_") || x.0 == "OUT_DIR").collect();
    let dir = std::env::current_dir().map_or(String::new(), |d| d.to_string_lossy().into_owned());
    all.push(Call { o: o.clone(), vars, dir });
    // What a go finds that it needs: files, by crate, that were asked for too late.
    let mut assets: HashMap<usize, Vec<String>> = HashMap::new();
    let mut more: Vec<(String, String)> = vec![];
    let mut base = o.base.clone();
    // Parts of the library that a call names are below all crates.
    let home = base.as_ref().and_then(|b| std::path::Path::new(b).parent().map(|p| p.to_path_buf()));
    for c in &mut all {
        c.o.threads = o.threads;
        c.o.externs.retain(|e| {
            let of_std = home.is_some() && std::path::Path::new(&e.1).parent() == home.as_deref();
            if of_std && !more.contains(e) {
                more.push(e.clone());
            }
            !of_std
        });
    }
    'again: loop {
        *LAST.get_mut() = None;
        let alone = opts::Opts { externs: more.clone(), base: base.clone(), ..o.clone() };
        let (on, std, _) = match drive::stand(&alone) {
            Ok(x) => x,
            Err(e) => {
                opts::error(&e, "");
                return 1;
            }
        };
        let mut ids: HashMap<String, u64> = HashMap::new();
        ON.store(true, Relaxed);
        MANY.store(true, Relaxed);
        for (i, c) in all.iter().enumerate() {
            surroundings(c);
            let last = i + 1 == all.len();
            ON.store(!last, Relaxed);
            let (mut externs, mut procs) = (vec![], vec![]);
            for (n, p) in &c.o.externs {
                let key = p.strip_suffix(".rmeta").or(p.strip_suffix(".rlib")).unwrap_or(p);
                match ids.get(key) {
                    Some(id) => externs.push((n.clone(), *id)),
                    None => match pm::open(n, p) {
                        Some(l) => procs.push(l),
                        None => {
                            opts::error(&format!("`{}` needs `{p}`, which is no crate of the tree", c.o.name), "");
                            return 1;
                        }
                    },
                }
            }
            externs.extend(std.iter().filter(|x| !c.o.externs.iter().any(|e| e.0 == x.0)).cloned());
            for f in [&c.o.rlib, &c.o.rmeta] {
                if let Some(k) = f.strip_suffix(".rmeta").or(f.strip_suffix(".rlib")) {
                    ids.insert(k.into(), i as u64 + 1);
                }
            }
            let began = std::time::Instant::now();
            let r = drive::once(Job {
                o: &c.o,
                base: on.clone(),
                externs,
                procs,
                given: None,
                assets: assets.get(&i).cloned().unwrap_or_default(),
                drops: true,
                lenient: false,
                prev: *LAST.get_mut(),
                nth: i as u64 + 1,
            });
            if std::env::var_os("TREE_TIMES").is_some() {
                eprintln!("crate {:28} {:8.2} ms", c.o.name, began.elapsed().as_secs_f64() * 1e3);
            }
            match r {
                Ok(()) => {}
                Err(Stop::Failed | Stop::Lenient) => {
                    eprintln!("tree: crate `{}` ({i}) failed", c.o.name);
                    return 1;
                }
                Err(Stop::Again) => {
                    let l = std::mem::take(&mut *crate::load::WANTED.lock().unwrap());
                    drive::DROPS.store(false, Relaxed);
                    if std::env::var_os("TREE_SAY").is_some() {
                        eprintln!("tree: again for `{}`: {l:?}", c.o.name);
                    }
                    assets.entry(i).or_default().extend(l);
                    continue 'again;
                }
                Err(Stop::More) => {
                    let l = std::mem::take(&mut *crate::realstd::WANTED.lock().unwrap());
                    if l.is_empty() {
                        eprintln!("tree: crate `{}` wants to go without some", c.o.name);
                        return 1;
                    }
                    if std::env::var_os("TREE_SAY").is_some() {
                        eprintln!("tree: `{}` wants {l:?}; there are {more:?} on {base:?}", c.o.name);
                    }
                    if more.len() > 20 {
                        return 1;
                    }
                    for n in l {
                        if let Ok(p) = crate::realstd::more(n) {
                            more.push((n.into(), p));
                        }
                        if let Some(Ok(b)) = crate::realstd::base_with(n) {
                            base = Some(b);
                        }
                    }
                    continue 'again;
                }
            }
        }
        if o.time {
            eprintln!("tree: {} crates, {:.2} ms", all.len(), start.elapsed().as_secs_f64() * 1e3);
        }
        return 0;
    }
}

#[allow(unused)]
fn unused(_: &target::Target, _: Arc<Image>, _: Libs) -> u32 {
    X0
}
pub fn place(g: &G) -> Free {
    free(g)
}

// ---------------------------------------------------------------- the whole build in one process

extern "C" {
    fn fork() -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
}
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lib,
    /// Has a process of its own, forked from this one when its libraries are there.
    Program,
    /// A build script to run.
    Run,
}
/// One line of the plan: what it is, which lines must be done before it, and the call.
struct Step {
    kind: Kind,
    needs: Vec<usize>,
    args: Vec<String>,
    call: Call,
}

fn steps(path: &str) -> Vec<Step> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let blank = opts::parse(&[String::from("x.rs")]);
    text.lines()
        .map(|l| {
            let mut parts = l.split('\x1f');
            let kind = match parts.next().unwrap() {
                "L" => Kind::Lib,
                "P" => Kind::Program,
                _ => Kind::Run,
            };
            let needs = parts.next().unwrap().split(' ').filter_map(|n| n.parse().ok()).collect();
            let (mut vars, mut dir, mut args) = (vec![], String::new(), vec![]);
            for a in parts {
                match a.chars().next() {
                    Some('\x1e') => vars.extend(a[1..].split_once('=').map(|x| (x.0.into(), x.1.into()))),
                    Some('\x1d') => dir = a[1..].into(),
                    _ => args.push(a.to_string()),
                }
            }
            let o = if kind == Kind::Run { blank.clone() } else { opts::parse(args.clone().leak()) };
            for d in image::DIRS.lock().unwrap().iter() {
                let mut l = DIRS.lock().unwrap();
                if !l.contains(d) {
                    l.push(d.clone());
                }
            }
            Step { kind, needs, args, call: Call { o, vars, dir } }
        })
        .collect()
}

/// Builds all of the plan. `o`: the options of the last program, of which only `time` counts here.
pub fn world(path: &str, o: &opts::Opts) -> i32 {
    let start = std::time::Instant::now();
    let ms = || start.elapsed().as_secs_f64() * 1e3;
    let mut all = steps(path);
    let say = o.time;
    if say {
        eprintln!("{:9.2} plan of {} steps read", ms(), all.len());
    }
    *image::DIRS.lock().unwrap() = std::mem::take(&mut *DIRS.lock().unwrap());
    // What parts of the library anybody names is below all crates.
    let mut more: Vec<(String, String)> = vec![];
    let mut base = o.base.clone();
    let home = base.as_ref().and_then(|b| std::path::Path::new(b).parent().map(|p| p.to_path_buf()));
    if all.iter().any(|s| s.call.o.procmac || s.call.o.name == "proc_macro2") {
        if let (Ok(p), Some(Ok(b))) = (crate::realstd::more("proc_macro"), crate::realstd::base_with("proc_macro")) {
            more.push(("proc_macro".into(), p));
            base = Some(b);
        }
    }
    for s in &mut all {
        s.call.o.threads = o.threads;
        s.call.o.externs.retain(|e| {
            let of_std = home.is_some() && std::path::Path::new(&e.1).parent() == home.as_deref();
            if of_std && !more.contains(e) {
                more.push(e.clone());
            }
            !of_std
        });
    }
    let (on, std, _) = match drive::stand(&opts::Opts { externs: more, base, ..o.clone() }) {
        Ok(x) => x,
        Err(e) => {
            opts::error(&e, "");
            return 1;
        }
    };
    MANY.store(true, Relaxed);
    let most = std::env::var("WORLD_CHILDREN").ok().and_then(|n| n.parse().ok()).unwrap_or(16usize);
    let mut ids: HashMap<String, u64> = HashMap::new();
    let mut done = vec![false; all.len()];
    let mut begun = vec![false; all.len()];
    let mut children: HashMap<i32, (usize, f64)> = HashMap::new();
    let (mut busy, mut idle, mut forks, mut programs) = (0.0, 0.0, 0.0, 0.0);
    ALL_HERE.store(std::env::var("WORLD_FORK").as_deref() == Ok("0"), Relaxed);
    // Everything before this is begun.
    let mut first = 0;
    // Libraries to read next. With `TREE_CHECK=fork` another process reads the same ones and checks their bodies too.
    let mut group = std::collections::VecDeque::new();
    let mut apart = false;
    let size = if std::env::var("TREE_CHECK").as_deref() == Ok("fork") {
        std::env::var("WORLD_GROUP").ok().and_then(|n| n.parse().ok()).unwrap_or(32usize)
    } else {
        1
    };
    loop {
        while first < all.len() && begun[first] {
            first += 1;
        }
        if first == all.len() && children.is_empty() && CHECKERS.lock().unwrap().is_empty() {
            break;
        }
        let ready = |i: &usize, done: &[bool]| all[*i].needs.iter().all(|n| done[*n]);
        // Programs first: others wait for some of them, and they take none of this thread's time.
        let mut next = (first..all.len())
            .find(|i| !begun[*i] && all[*i].kind != Kind::Lib && children.len() < most && ready(i, &done));
        if next.is_none() || apart {
            if group.is_empty() {
                if apart {
                    std::process::exit(0);
                }
                // As many as can be done one after the other from what is there now.
                let mut then = done.clone();
                for i in first..all.len() {
                    if group.len() < size && !begun[i] && all[i].kind == Kind::Lib && ready(&i, &then) {
                        then[i] = true;
                        group.push_back(i);
                    }
                }
                if size > 1 && !group.is_empty() {
                    if checker(o) == (true, true) {
                        apart = true;
                        children.clear();
                    }
                    CHECK.store(apart, Relaxed);
                }
            }
            next = group.front().copied();
        }
        // Who is done? Waits only if there is nothing else to do.
        if apart {
        } else if !children.is_empty() || !CHECKERS.lock().unwrap().is_empty() {
            let (mut status, began) = (0, ms());
            let pid = unsafe { waitpid(-1, &mut status, next.is_none() as i32 ^ 1) };
            if checked(pid, status) {
                continue;
            }
            if next.is_none() {
                idle += ms() - began;
            }
            if let Some((i, since)) = children.remove(&pid) {
                if status != 0 {
                    eprintln!("world: step {i} `{}` failed: {status:x}", all[i].args.first().map_or("", |a| a) .to_owned() + " " + &all[i].call.o.name);
                    return 1;
                }
                if say {
                    eprintln!("{since:9.2} to {:9.2}  {} {}", ms(), if all[i].kind == Kind::Run { "run" } else { "program" }, if all[i].kind == Kind::Run { all[i].args[0].clone() } else { all[i].call.o.name.clone() });
                }
                done[i] = true;
                continue;
            }
        }
        let Some(i) = next else { continue };
        let s = &all[i];
        begun[i] = true;
        if group.front() == Some(&i) {
            group.pop_front();
        }
        if s.kind == Kind::Run {
            let dir = s.call.vars.iter().find(|v| v.0 == "OUT_DIR").map(|v| v.1.clone()).unwrap_or_default();
            let _ = std::fs::create_dir_all(&dir);
            let out = std::fs::File::create(format!("{dir}/../output")).ok();
            let mut c = std::process::Command::new(&s.args[0]);
            c.args(&s.args[1..]).envs(s.call.vars.iter().map(|v| (&v.0, &v.1))).current_dir(&s.call.dir);
            if let Some(f) = out {
                c.stdout(f);
            }
            c.stderr(std::process::Stdio::null());
            match c.spawn() {
                Ok(k) => {
                    children.insert(k.id() as i32, (i, ms()));
                }
                Err(e) => {
                    eprintln!("world: {}: {e}", s.args[0]);
                    return 1;
                }
            }
            continue;
        }
        if s.kind == Kind::Program && !ALL_HERE.load(Relaxed) {
            let began = ms();
            let pid = unsafe { fork() };
            if pid != 0 {
                forks += ms() - began;
                children.insert(pid, (i, began));
                continue;
            }
            crate::par::forked();
        }
        let c = &s.call;
        surroundings(c);
        ON.store(s.kind == Kind::Lib, Relaxed);
        let (mut externs, mut procs) = (vec![], vec![]);
        for (n, p) in &c.o.externs {
            let key = p.strip_suffix(".rmeta").or(p.strip_suffix(".rlib")).unwrap_or(p);
            match ids.get(key) {
                Some(id) => externs.push((n.clone(), *id)),
                None => match pm::open(n, p) {
                    Some(l) => procs.push(l),
                    None => {
                        eprintln!("world: `{}` needs `{p}`, which is no crate of the plan", c.o.name);
                        std::process::exit(1);
                    }
                },
            }
        }
        externs.extend(std.iter().filter(|x| !c.o.externs.iter().any(|e| e.0 == x.0)).cloned());
        let began = ms();
        let r = drive::once(Job {
            o: &c.o,
            base: on.clone(),
            externs,
            procs,
            given: None,
            assets: vec![],
            drops: true,
            lenient: false,
            prev: *LAST.get_mut(),
            nth: i as u64 + 1,
        });
        if r != Ok(()) {
            let why = match r {
                Err(Stop::Again) => format!("again: {:?}", crate::load::WANTED.lock().unwrap()),
                Err(Stop::More) => format!("more: {:?}", crate::realstd::WANTED.lock().unwrap()),
                _ => String::new(),
            };
            eprintln!("world: `{}` failed {why}", c.o.name);
            std::process::exit(1);
        }
        if s.kind == Kind::Program {
            if !ALL_HERE.load(Relaxed) {
                std::process::exit(0);
            }
            programs += ms() - began;
            done[i] = true;
            if say {
                eprintln!("{began:9.2} to {:9.2}  program {}", ms(), c.o.name);
            }
            continue;
        }
        busy += ms() - began;
        if say {
            eprintln!("{began:9.2} to {:9.2}  lib {}", ms(), c.o.name);
        }
        for f in [&c.o.rlib, &c.o.rmeta] {
            if let Some(k) = f.strip_suffix(".rmeta").or(f.strip_suffix(".rlib")) {
                ids.insert(k.into(), i as u64 + 1);
            }
        }
        done[i] = true;
    }
    if say {
        let [w, f] = [&SPENT[0], &SPENT[1]].map(|x| x.load(Relaxed) as f64 / 1e6);
        eprintln!("checks: waited {w:.0} for a place, forked for {f:.0}");
        let peak = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let peak = peak.lines().find(|l| l.starts_with("VmHWM")).unwrap_or("").to_string();
        let last = LAST.get_mut().unwrap();
        eprintln!("programs here: {programs:.0} ms; {peak}; {} M tokens of expansions, {} M of bodies, {} types, {} fns", (last.mac.xnext.0.load(Relaxed) - crate::X0 as usize) >> 20, (BODIES.load(Relaxed) - crate::lex::SIGS) >> 20, last.tys.len(), last.fns.len());
        let m = MADE.lock().unwrap();
        let (n, bytes) = m.1;
        eprintln!("machine code of instances: {n} with {} KB for all programs; {} different ones with {} KB", bytes >> 10, m.0.len(), m.0.values().sum::<usize>() >> 10);
        eprintln!("{:9.2} all; libraries {busy:.2}, waited {idle:.2}, forks {forks:.2}", ms());
    }
    0
}

/// Nanoseconds that the checks took of the first process: waiting for a place, forking.
static SPENT: [AtomicUsize; 2] = [const { AtomicUsize::new(0) }; 2];
/// Processes that check the bodies of a library, each forked when its signatures were there.
static CHECK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CHECKERS: std::sync::Mutex<Vec<(i32, String)>> = std::sync::Mutex::new(vec![]);

/// Whether to check the bodies here, and whether this process is for nothing else. What bodies need, as expansions, goes
/// with the process that checks them: with 200 crates the tables would be full.
pub fn checker(o: &opts::Opts) -> (bool, bool) {
    if std::env::var("TREE_CHECK").as_deref() != Ok("fork") {
        return (checks(o), false);
    }
    let most = std::env::var("WORLD_CHECKERS").ok().and_then(|n| n.parse().ok()).unwrap_or(14usize);
    let full = |l: &[(i32, String)]| (l.len() >= most).then(|| l[0].0);
    let began = std::time::Instant::now();
    let oldest = full(&CHECKERS.lock().unwrap());
    if let Some(p) = oldest {
        let mut status = 0;
        let pid = unsafe { waitpid(p, &mut status, 0) };
        checked(pid, status);
    }
    let waited = began.elapsed().as_nanos() as usize;
    let pid = unsafe { fork() };
    if pid != 0 {
        SPENT[0].fetch_add(waited, Relaxed);
        SPENT[1].fetch_add(began.elapsed().as_nanos() as usize - waited, Relaxed);
    }
    match pid {
        0 => {
            crate::par::forked();
            CHECKERS.lock().unwrap().clear();
            (true, true)
        }
        pid => {
            CHECKERS.lock().unwrap().push((pid, o.name.clone()));
            (false, false)
        }
    }
}
/// `pid` is over. Whether it was one of these.
fn checked(pid: i32, status: i32) -> bool {
    let mut l = CHECKERS.lock().unwrap();
    let Some(i) = l.iter().position(|c| c.0 == pid) else { return false };
    let (_, name) = l.remove(i);
    if status != 0 {
        eprintln!("world: the bodies of `{name}` are wrong: {status:x}");
        std::process::exit(1);
    }
    true
}

/// Programs are compiled in this process too.
pub static ALL_HERE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
type Made = (std::collections::BTreeMap<(u32, u32), usize>, (usize, usize));
/// Instances that programs have, with the bytes of their code; how many and how much with each counted for each program.
static MADE: std::sync::Mutex<Made> = std::sync::Mutex::new((std::collections::BTreeMap::new(), (0, 0)));

/// Notes which instances the program `o` is made of. Numbers of fns and types are those of the whole build.
pub fn made(g: &G, order: &crate::link::Order, o: &opts::Opts) {
    if !ALL_HERE.load(Relaxed) {
        return;
    }
    let mut m = MADE.lock().unwrap();
    let (mut n, mut all, mut new, mut fresh) = (0, 0, 0, 0);
    for (i, b) in order.batch_of.iter().enumerate() {
        if *b == u32::MAX {
            continue;
        }
        let (b, x) = (&order.batches[*b as usize], g.insts.raw_get(i as u32));
        let size = (b.end - b.start) as usize;
        (n, all) = (n + 1, all + size);
        if m.0.insert((x.f, x.args), size).is_none() {
            (new, fresh) = (new + 1, fresh + size);
        }
    }
    m.1 = (m.1 .0 + n, m.1 .1 + all);
    if std::env::var_os("MADE").is_some() {
        eprintln!("made {}: {n} instances with {} KB, of them new {new} with {} KB", o.name, all >> 10, fresh >> 10);
    }
}

/// What the linking of a program writes over in the table of all fns.
pub fn imports(g: &G) -> Vec<(usize, u32)> {
    if !ALL_HERE.load(Relaxed) {
        return vec![];
    }
    (0..g.fns.len()).filter(|f| g.fns[*f].body == 0).map(|f| (f, g.fns[f].import)).collect()
}

/// Where the expansions of bodies go on.
static BODIES: AtomicUsize = AtomicUsize::new(crate::lex::SIGS);
/// From here on expansions are those of the bodies of a program: they get a place of their own. Where those of
/// signatures go on.
pub fn aside(g: &G) -> usize {
    let at = g.mac.xnext.0.load(Relaxed);
    if ALL_HERE.load(Relaxed) {
        assert!(at < crate::lex::SIGS, "signatures take too much space");
        END.store(at, Relaxed);
        PROGRAM.fetch_add(1, Relaxed);
        g.mac.xnext.0.store(BODIES.load(Relaxed), Relaxed);
    }
    at
}
pub fn back(g: &G, signatures: usize) {
    BODIES.store((g.mac.xnext.0.load(Relaxed) + 64).next_multiple_of(64), Relaxed);
    g.mac.xnext.0.store(signatures, Relaxed);
}
static END: AtomicUsize = AtomicUsize::new(0);
/// The end of the expansions of this crate, without those that are aside.
pub fn expansions(g: &G) -> u32 {
    let at = g.mac.xnext.0.load(Relaxed);
    if at >= crate::lex::SIGS && ALL_HERE.load(Relaxed) { END.load(Relaxed) as u32 } else { at as u32 }
}

/// The numbers of the closures and constants in bodies of other crates, and which program had them last: these get the
/// same ones in each program, as types with these closures stay. But only once in each: a body may be read twice, by two
/// threads, and one of them would begin a constant again that the other is using.
static KEYS: std::sync::Mutex<std::collections::BTreeMap<[u32; 4], (u32, usize)>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());
static PROGRAM: AtomicUsize = AtomicUsize::new(0);
pub fn made_before(k: [u32; 4]) -> Option<u32> {
    if !ALL_HERE.load(Relaxed) {
        return None;
    }
    let now = PROGRAM.load(Relaxed);
    let mut l = KEYS.lock().unwrap();
    let x = l.get_mut(&k).filter(|x| x.1 != now)?;
    x.1 = now;
    Some(x.0)
}
pub fn note_made(k: [u32; 4], i: u32) {
    if ALL_HERE.load(Relaxed) {
        KEYS.lock().unwrap().entry(k).or_insert((i, PROGRAM.load(Relaxed)));
    }
}
